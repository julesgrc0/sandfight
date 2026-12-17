use crate::battle_view::PLANE_FRAME_SECONDS;
use crate::dev::shortcuts::command_held;
use crate::dev::sprite_editor::{Ink, MAX_FRAMES, SpriteEditor, Tool};
use crate::gfx::color;
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::settings_screen::{DragInput, ListDrag, scrolled};
use crate::sprites::{ANIMATION_TICKS, animation_frame};
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::look::{Look, styled_with};
use sf_assets::{Catalog, Icon, PALETTE, Pixel, Rgba, RgbaImage, SpriteFile, SpriteId, Team};

const SPEEDS: [(f32, &str); 3] = [(0.5, "x0,5"), (1.0, "x1"), (2.0, "x2")];
const DEFAULT_SPEED: usize = 1;
const GRID_MIN_ZOOM: i32 = 6;
const PREVIEW_ZOOM: i32 = 4;
const TICKS_PER_SECOND: f32 = 60.0;
const LOOKS_FILE: &str = "looks.sfs";
const SWATCH_COLUMNS: i32 = 6;
const SWATCH_COUNT: usize = 4 + PALETTE.len();
const LEFT_WIDTH: i32 = 150;
const RIGHT_WIDTH: i32 = 124;
const PREVIEW_HEIGHT: i32 = 56;
const DIALOG_WIDTH: i32 = 280;
const GRID_SHADE: Color = Color::new(0, 0, 0, 70);
const VEIL: Color = Color::new(0, 0, 0, 150);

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

pub fn line_pixels(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    (0..=steps)
        .map(|step| {
            if steps == 0 {
                return from;
            }
            let along =
                |a: i32, b: i32| a + ((b - a) as f32 * step as f32 / steps as f32).round() as i32;
            (along(from.0, to.0), along(from.1, to.1))
        })
        .collect()
}

pub fn preview_frame(name: &str, clock: f32, frames: usize) -> usize {
    let frames = frames.max(1);
    if name == SpriteId::PlaneCargo.name() || name == SpriteId::PlaneJet.name() {
        return (clock / PLANE_FRAME_SECONDS) as usize % frames;
    }
    animation_frame((clock * TICKS_PER_SECOND) as u64, frames)
}

pub fn animation_seconds_per_frame() -> f32 {
    ANIMATION_TICKS as f32 / TICKS_PER_SECOND
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteLayout {
    pub list: Rect,
    pub row: i32,
    pub visible_rows: usize,
    pub back: Rect,
    pub readout: Rect,
    pub canvas: Rect,
    pub thumbs: Rect,
    pub thumb_size: i32,
    pub thumb_gap: i32,
    pub frame_buttons: [Rect; 5],
    pub swatches: Vec<Rect>,
    pub tools: [Rect; 2],
    pub team: [Rect; 3],
    pub look: [Rect; 3],
    pub preview: Rect,
    pub play: Rect,
    pub speeds: [Rect; 3],
    pub undo: Rect,
    pub save: Rect,
    pub status: Rect,
}

impl SpriteLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![
            self.list,
            self.back,
            self.readout,
            self.canvas,
            self.thumbs,
            self.preview,
            self.play,
            self.undo,
            self.save,
            self.status,
        ];
        rects.extend(self.frame_buttons);
        rects.extend(self.swatches.iter().copied());
        rects.extend(self.tools);
        rects.extend(self.team);
        rects.extend(self.look);
        rects.extend(self.speeds);
        rects
    }

    pub fn thumb(&self, index: usize) -> Rect {
        Rect {
            x: self.thumbs.x + index as i32 * (self.thumb_size + self.thumb_gap),
            y: self.thumbs.y,
            w: self.thumb_size,
            h: self.thumb_size,
        }
    }
}

pub(crate) fn split_row(area: Rect, parts: i32, gap: i32) -> Vec<Rect> {
    let width = (area.w - gap * (parts - 1)) / parts;
    (0..parts)
        .map(|index| Rect {
            x: area.x + index * (width + gap),
            y: area.y,
            w: width,
            h: area.h,
        })
        .collect()
}

pub(crate) fn stepper(area: Rect, gap: i32) -> [Rect; 3] {
    let side = area.h;
    [
        Rect {
            x: area.x,
            y: area.y,
            w: side,
            h: side,
        },
        Rect {
            x: area.x + side + gap,
            y: area.y,
            w: area.w - 2 * side - 2 * gap,
            h: side,
        },
        Rect {
            x: area.x + area.w - side,
            y: area.y,
            w: side,
            h: side,
        },
    ]
}

pub fn sprite_layout(screen: (i32, i32), scale: i32, text: i32) -> SpriteLayout {
    let margin = 4 * scale;
    let gap = 2 * scale;
    let row = text + 6 * scale;
    let status = Rect {
        x: margin,
        y: screen.1 - margin - row,
        w: screen.0 - 2 * margin,
        h: row,
    };
    let top = margin;
    let bottom = status.y - gap;
    let list = Rect {
        x: margin,
        y: top,
        w: LEFT_WIDTH * scale,
        h: bottom - top,
    };
    let right_w = RIGHT_WIDTH * scale;
    let right_x = screen.0 - margin - right_w;
    let center_x = list.x + list.w + 2 * gap;
    let center_w = right_x - 2 * gap - center_x;
    let back = Rect {
        x: center_x,
        y: top,
        w: row,
        h: row,
    };
    let readout = Rect {
        x: center_x + row + gap,
        y: top,
        w: center_w - row - gap,
        h: row,
    };
    let button_row = bottom - row;
    let mut frame_buttons = [Rect::default(); 5];
    for (index, slot) in frame_buttons.iter_mut().enumerate() {
        *slot = Rect {
            x: center_x + index as i32 * (row + gap),
            y: button_row,
            w: row,
            h: row,
        };
    }
    let thumb_size =
        ((center_w - (MAX_FRAMES as i32 - 1) * gap) / MAX_FRAMES as i32).clamp(1, 2 * row);
    let thumbs = Rect {
        x: center_x,
        y: button_row - gap - thumb_size,
        w: center_w,
        h: thumb_size,
    };
    let canvas_top = top + row + gap;
    let canvas = Rect {
        x: center_x,
        y: canvas_top,
        w: center_w,
        h: thumbs.y - gap - canvas_top,
    };
    let swatch = (right_w - (SWATCH_COLUMNS - 1) * gap) / SWATCH_COLUMNS;
    let grid_w = SWATCH_COLUMNS * swatch + (SWATCH_COLUMNS - 1) * gap;
    let grid_x = right_x + (right_w - grid_w) / 2;
    let swatches: Vec<Rect> = (0..SWATCH_COUNT as i32)
        .map(|index| Rect {
            x: grid_x + (index % SWATCH_COLUMNS) * (swatch + gap),
            y: top + (index / SWATCH_COLUMNS) * (swatch + gap),
            w: swatch,
            h: swatch,
        })
        .collect();
    let grid_rows = (SWATCH_COUNT as i32 + SWATCH_COLUMNS - 1) / SWATCH_COLUMNS;
    let mut y = top + grid_rows * (swatch + gap);
    let mut next_row = |height: i32| {
        let area = Rect {
            x: right_x,
            y,
            w: right_w,
            h: height,
        };
        y += height + gap;
        area
    };
    let tools_area = next_row(row);
    let tool_rects = split_row(tools_area, 2, gap);
    let team = stepper(next_row(row), gap);
    let look = stepper(next_row(row), gap);
    let preview = next_row(PREVIEW_HEIGHT * scale);
    let play_area = next_row(row);
    let play = Rect {
        x: play_area.x,
        y: play_area.y,
        w: row,
        h: row,
    };
    let speed_area = Rect {
        x: play_area.x + row + gap,
        y: play_area.y,
        w: play_area.w - row - gap,
        h: row,
    };
    let speed_rects = split_row(speed_area, 3, gap);
    let history = split_row(next_row(row), 2, gap);
    SpriteLayout {
        list,
        row,
        visible_rows: (list.h / row).max(1) as usize,
        back,
        readout,
        canvas,
        thumbs,
        thumb_size,
        thumb_gap: gap,
        frame_buttons,
        swatches,
        tools: [tool_rects[0], tool_rects[1]],
        team,
        look,
        preview,
        play,
        speeds: [speed_rects[0], speed_rects[1], speed_rects[2]],
        undo: history[0],
        save: history[1],
        status,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogLayout {
    pub card: Rect,
    pub title: Rect,
    pub buttons: [Rect; 3],
}

pub fn dialog_layout(screen: (i32, i32), scale: i32, text: i32) -> DialogLayout {
    let pad = 6 * scale;
    let gap = 2 * scale;
    let row = text + 6 * scale;
    let width = (DIALOG_WIDTH * scale).min(screen.0 - 2 * pad);
    let height = 2 * pad + 2 * row + gap;
    let card = Rect {
        x: (screen.0 - width) / 2,
        y: (screen.1 - height) / 2,
        w: width,
        h: height,
    };
    let title = Rect {
        x: card.x + pad,
        y: card.y + pad,
        w: width - 2 * pad,
        h: row,
    };
    let area = Rect {
        x: title.x,
        y: title.y + row + gap,
        w: title.w,
        h: row,
    };
    let parts = split_row(area, 3, gap);
    DialogLayout {
        card,
        title,
        buttons: [parts[0], parts[1], parts[2]],
    }
}

pub(crate) fn bounds(rect: &Rect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

fn sprite_id(name: &str) -> Option<SpriteId> {
    SpriteId::ALL.into_iter().find(|id| id.name() == name)
}

fn looks_layers(files: &[SpriteFile]) -> &[sf_assets::SheetSprite] {
    files
        .iter()
        .find(|file| file.path.ends_with(LOOKS_FILE))
        .map_or(&[], |file| &file.sprites[..])
}

fn pixel_color(pixel: Pixel, team: Team) -> Option<Rgba> {
    let colors = team.colors();
    match pixel {
        Pixel::Clear => None,
        Pixel::Color(rgba) => Some(rgba),
        Pixel::TeamLight => Some(colors.light),
        Pixel::TeamBase => Some(colors.base),
        Pixel::TeamDark => Some(colors.dark),
    }
}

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

fn file_label(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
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

pub struct SpriteView {
    first_row: usize,
    drag: ListDrag,
    list_press: Option<Entry>,
    zoom: Option<i32>,
    last_pixel: Option<(i32, i32)>,
    stroking: bool,
    playing: bool,
    speed: usize,
    clock: f32,
    team: usize,
    look: Option<usize>,
    cache: Option<(u64, Catalog)>,
}

impl Default for SpriteView {
    fn default() -> Self {
        SpriteView {
            first_row: 0,
            drag: ListDrag::default(),
            list_press: None,
            zoom: None,
            last_pixel: None,
            stroking: false,
            playing: true,
            speed: DEFAULT_SPEED,
            clock: 0.0,
            team: 0,
            look: None,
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

    fn preview_image(&mut self, editor: &SpriteEditor, frame: usize) -> RgbaImage {
        let sprite = editor.sprite();
        let team = self.team();
        let look = self.look.map(|index| Look::ALL[index]);
        let (Some(look), Some(id)) = (look, sprite_id(&sprite.name)) else {
            return sprite.render(frame, team);
        };
        let revision = editor.revision();
        let stale = match &self.cache {
            Some((cached, _)) => *cached != revision,
            None => true,
        };
        if stale {
            self.cache = Some((revision, Catalog::from_files(editor.files())));
        }
        match &self.cache {
            Some((_, catalog)) => {
                styled_with(catalog, looks_layers(editor.files()), id, frame, team, look)
            }
            None => sprite.render(frame, team),
        }
    }

    fn draw_image(d: &mut impl RaylibDraw, image: &RgbaImage, origin: (i32, i32), zoom: i32) {
        for y in 0..image.height {
            for x in 0..image.width {
                let pixel = image.get(x, y);
                if pixel.a > 0 {
                    d.draw_rectangle(
                        origin.0 + x as i32 * zoom,
                        origin.1 + y as i32 * zoom,
                        zoom,
                        zoom,
                        color(pixel),
                    );
                }
            }
        }
    }

    fn draw_pixels(
        d: &mut impl RaylibDraw,
        pixels: &[Pixel],
        width: u32,
        team: Team,
        origin: (i32, i32),
        zoom: i32,
    ) {
        for (index, pixel) in pixels.iter().enumerate() {
            if let Some(rgba) = pixel_color(*pixel, team) {
                let x = (index as u32 % width) as i32;
                let y = (index as u32 / width) as i32;
                d.draw_rectangle(
                    origin.0 + x * zoom,
                    origin.1 + y * zoom,
                    zoom,
                    zoom,
                    color(rgba),
                );
            }
        }
    }

    fn draw_checker(d: &mut impl RaylibDraw, rect: &Rect, cell: i32) {
        let dark = color(theme().panel);
        let light = color(theme().button);
        d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, dark);
        let columns = (rect.w + cell - 1) / cell;
        let rows = (rect.h + cell - 1) / cell;
        for row in 0..rows {
            for column in 0..columns {
                if (row + column) % 2 == 1 {
                    let w = cell.min(rect.w - column * cell);
                    let h = cell.min(rect.h - row * cell);
                    d.draw_rectangle(rect.x + column * cell, rect.y + row * cell, w, h, light);
                }
            }
        }
    }

    pub fn frame(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &mut UiResources,
        editor: &mut SpriteEditor,
        context: &FrameContext,
    ) -> Vec<ViewEvent> {
        let idle = FrameInput::default();
        let input = if context.locked { &idle } else { context.input };
        let scale = context.scale;
        ui.update_text_size(d, scale);
        let layout = sprite_layout(context.screen, scale, ui.text_size(scale));
        let mut events = Vec::new();
        d.clear_background(color(theme().background));
        if context.locked {
            d.gui_lock();
        }
        self.handle_keys(editor, input, &mut events);
        self.draw_list(d, ui, editor, input, &layout, scale);
        self.draw_canvas(d, ui, editor, input, &layout, scale);
        self.draw_frames(d, ui, editor, input, &layout);
        self.draw_tools(d, ui, editor, input, &layout, scale);
        self.draw_preview(d, ui, editor, &layout, scale, context.seconds);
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
        d.gui_unlock();
        events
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
        if !message.is_empty() {
            line.push_str("  ");
            line.push_str(message);
        }
        line
    }

    fn handle_keys(
        &mut self,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        events: &mut Vec<ViewEvent>,
    ) {
        let control = command_held(&input.down);
        for key in &input.pressed {
            match key {
                Key::Z if control => {
                    editor.undo();
                }
                Key::S if control => events.push(ViewEvent::Save),
                Key::B if !control => editor.set_tool(Tool::Brush),
                Key::E if !control => editor.set_tool(Tool::Eraser),
                Key::Left => editor.set_frame(editor.frame().saturating_sub(1)),
                Key::Right => editor.set_frame(editor.frame() + 1),
                Key::Space => self.playing = !self.playing,
                _ => {}
            }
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
                editor.select(file, sprite);
                self.zoom = None;
                self.clock = 0.0;
            }
            self.list_press = None;
        }
    }

    fn draw_canvas(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
        scale: i32,
    ) {
        let canvas = layout.canvas;
        let (width, height) = {
            let sprite = editor.sprite();
            (sprite.width as i32, sprite.height as i32)
        };
        let fit = (canvas.w / width).min(canvas.h / height).max(1);
        let mut zoom = self.zoom.map_or(fit, |chosen| chosen.clamp(1, fit));
        if canvas.contains(input.mouse) && input.wheel != 0.0 {
            zoom = (zoom + input.wheel.signum() as i32).clamp(1, fit);
            self.zoom = Some(zoom);
        }
        let origin = (
            canvas.x + (canvas.w - width * zoom) / 2,
            canvas.y + (canvas.h - height * zoom) / 2,
        );
        let cell = (
            (input.mouse.0.floor() as i32 - origin.0).div_euclid(zoom),
            (input.mouse.1.floor() as i32 - origin.1).div_euclid(zoom),
        );
        let hovered = (canvas.contains(input.mouse)
            && cell.0 >= 0
            && cell.1 >= 0
            && cell.0 < width
            && cell.1 < height)
            .then_some(cell);
        if input.left_pressed && canvas.contains(input.mouse) {
            editor.begin_stroke();
            self.stroking = true;
            self.last_pixel = None;
        }
        if self.stroking && input.left_down {
            match hovered {
                Some(target) => {
                    let from = self.last_pixel.unwrap_or(target);
                    for (x, y) in line_pixels(from, target) {
                        editor.paint(x, y);
                    }
                    self.last_pixel = Some(target);
                }
                None => self.last_pixel = None,
            }
        }
        if self.stroking && !input.left_down {
            editor.end_stroke();
            self.stroking = false;
            self.last_pixel = None;
        }
        if input.right_pressed
            && let Some((x, y)) = hovered
        {
            editor.pick(x, y);
        }
        d.draw_rectangle(
            canvas.x,
            canvas.y,
            canvas.w,
            canvas.h,
            color(theme().button_hover),
        );
        let area = Rect {
            x: origin.0,
            y: origin.1,
            w: width * zoom,
            h: height * zoom,
        };
        Self::draw_checker(d, &area, (zoom / 2).max(1));
        let sprite = editor.sprite();
        Self::draw_pixels(
            d,
            &sprite.frames[editor.frame()],
            sprite.width,
            self.team(),
            origin,
            zoom,
        );
        if zoom >= GRID_MIN_ZOOM {
            for x in 0..=width {
                d.draw_rectangle(origin.0 + x * zoom, origin.1, 1, height * zoom, GRID_SHADE);
            }
            for y in 0..=height {
                d.draw_rectangle(origin.0, origin.1 + y * zoom, width * zoom, 1, GRID_SHADE);
            }
        }
        if let Some((x, y)) = hovered {
            let frame = Rectangle::new(
                (origin.0 + x * zoom) as f32,
                (origin.1 + y * zoom) as f32,
                zoom as f32,
                zoom as f32,
            );
            d.draw_rectangle_lines_ex(frame, scale as f32, color(theme().accent));
        }
        let readout = match hovered {
            Some((x, y)) => format!("{x},{y}  x{zoom}"),
            None => format!("x{zoom}"),
        };
        ui.draw_text(
            d,
            &readout,
            (
                layout.readout.x,
                layout.readout.y + (layout.readout.h - ui.text_size(scale)) / 2,
            ),
            scale,
            theme().text,
        );
    }

    fn draw_frames(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
    ) {
        let count = editor.frame_count();
        for index in 0..count {
            let rect = layout.thumb(index);
            Self::draw_checker(d, &rect, (rect.w / 4).max(1));
            let sprite = editor.sprite();
            let zoom = (rect.w / sprite.width as i32)
                .min(rect.h / sprite.height as i32)
                .max(1);
            let origin = (
                rect.x + (rect.w - sprite.width as i32 * zoom) / 2,
                rect.y + (rect.h - sprite.height as i32 * zoom) / 2,
            );
            Self::draw_pixels(
                d,
                &sprite.frames[index],
                sprite.width,
                self.team(),
                origin,
                zoom,
            );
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

    fn draw_tools(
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
                None => Self::draw_checker(d, rect, (rect.w / 3).max(1)),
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

    fn draw_preview(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &SpriteEditor,
        layout: &SpriteLayout,
        scale: i32,
        seconds: f32,
    ) {
        if self.playing {
            self.clock += seconds * SPEEDS[self.speed].0;
        }
        let count = editor.frame_count();
        let frame = if self.playing {
            preview_frame(&editor.sprite().name, self.clock, count)
        } else {
            editor.frame()
        };
        ui.draw_card(d, &layout.preview);
        let image = self.preview_image(editor, frame);
        let zoom = PREVIEW_ZOOM * scale;
        let origin = (
            layout.preview.x + (layout.preview.w - image.width as i32 * zoom) / 2,
            layout.preview.y + (layout.preview.h - image.height as i32 * zoom) / 2,
        );
        Self::draw_image(d, &image, origin, zoom);
    }

    fn draw_history(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        layout: &SpriteLayout,
        events: &mut Vec<ViewEvent>,
    ) {
        let icon = if self.playing {
            Icon::Pause
        } else {
            Icon::Play
        };
        if ui.press(
            d,
            bounds(&layout.play),
            ("", Some(icon)),
            Emphasis::Normal,
            true,
        ) {
            self.playing = !self.playing;
        }
        for (index, rect) in layout.speeds.iter().enumerate() {
            let emphasis = if index == self.speed {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(rect), (SPEEDS[index].1, None), emphasis, true) {
                self.speed = index;
            }
        }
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
    d.draw_rectangle(0, 0, screen.0, screen.1, VEIL);
    ui.draw_card(d, &layout.card);
    ui.draw_centered(
        d,
        "Modifications non enregistrées",
        &layout.title,
        scale,
        theme().text,
    );
    let choices = [
        ("Enregistrer", LeaveChoice::Save, Emphasis::Primary),
        ("Abandonner", LeaveChoice::Discard, Emphasis::Normal),
        ("Annuler", LeaveChoice::Cancel, Emphasis::Normal),
    ];
    let mut picked = None;
    for (rect, (label, choice, emphasis)) in layout.buttons.iter().zip(choices) {
        if ui.press(d, bounds(rect), (label, None), emphasis, true) {
            picked = Some(choice);
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [((i32, i32), i32); 2] = [((800, 600), 1), ((1280, 720), 2)];
    const FONT_HEIGHT: i32 = 11;

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.w > 0
            && rect.h > 0
            && rect.x >= 0
            && rect.y >= 0
            && rect.x + rect.w <= screen.0
            && rect.y + rect.h <= screen.1
    }

    #[test]
    fn sprite_editor_layout_fits_800x600_and_1280x720() {
        for (screen, scale) in SCREENS {
            let layout = sprite_layout(screen, scale, FONT_HEIGHT * scale);
            let rects = layout.rects();
            for (index, rect) in rects.iter().enumerate() {
                assert!(inside(rect, screen), "{screen:?} {index} {rect:?}");
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
            for index in 0..MAX_FRAMES {
                let thumb = layout.thumb(index);
                assert!(thumb.x + thumb.w <= layout.thumbs.x + layout.thumbs.w);
            }
            assert!(layout.visible_rows >= 10);
            assert!(layout.canvas.w >= 200 && layout.canvas.h >= 200);
            let dialog = dialog_layout(screen, scale, FONT_HEIGHT * scale);
            assert!(inside(&dialog.card, screen));
            for button in dialog.buttons {
                assert!(inside(&button, screen));
                assert!(
                    button.x >= dialog.card.x
                        && button.x + button.w <= dialog.card.x + dialog.card.w
                );
            }
            assert!(!dialog.buttons[0].intersects(&dialog.buttons[1]));
            assert!(!dialog.buttons[1].intersects(&dialog.buttons[2]));
            assert!(dialog.title.y + dialog.title.h <= dialog.buttons[0].y);
        }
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

    #[test]
    fn line_pixels_join_both_ends_without_gaps() {
        let line = line_pixels((0, 0), (5, 2));
        assert_eq!(line.first(), Some(&(0, 0)));
        assert_eq!(line.last(), Some(&(5, 2)));
        assert_eq!(line.len(), 6);
        for pair in line.windows(2) {
            assert!((pair[1].0 - pair[0].0).abs() <= 1 && (pair[1].1 - pair[0].1).abs() <= 1);
        }
        assert_eq!(line_pixels((3, 3), (3, 3)), vec![(3, 3)]);
        assert_eq!(line_pixels((4, 1), (1, 1)).len(), 4);
    }

    #[test]
    fn preview_runs_at_the_game_cadence() {
        let step = animation_seconds_per_frame();
        assert_eq!(preview_frame("unit_walk", 0.0, 4), 0);
        assert_eq!(preview_frame("unit_walk", step * 1.01, 4), 1);
        assert_eq!(preview_frame("unit_walk", step * 4.01, 4), 0);
        assert_eq!(preview_frame("plane_jet", PLANE_FRAME_SECONDS * 1.01, 2), 1);
        assert_eq!(
            preview_frame("plane_cargo", PLANE_FRAME_SECONDS * 2.01, 2),
            0
        );
    }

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
