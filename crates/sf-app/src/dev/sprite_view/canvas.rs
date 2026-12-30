use super::SpriteView;
use super::layout::{SpriteLayout, bounds};
use crate::dev::sprite_editor::SpriteEditor;
use crate::gfx::color;
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::theme::theme;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::{Pixel, Rgba, RgbaImage, Team};

pub const MIN_ZOOM: i32 = 1;
pub const MAX_ZOOM: i32 = 40;
const GRID_MIN_ZOOM: i32 = 6;
const GRID_SHADE: Color = Color::new(0, 0, 0, 70);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub zoom: i32,
    pub pan: (i32, i32),
    area: Rect,
    size: (i32, i32),
}

fn pixel_under(mouse: (f32, f32)) -> (i32, i32) {
    (mouse.0.floor() as i32, mouse.1.floor() as i32)
}

impl Canvas {
    pub fn new(area: Rect, size: (i32, i32), zoom: i32, pan: (i32, i32)) -> Canvas {
        let size = (size.0.max(1), size.1.max(1));
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let mut canvas = Canvas {
            zoom,
            pan: (0, 0),
            area,
            size,
        };
        let centred = canvas.origin();
        let kept = |wanted: i32, centred: i32, start: i32, length: i32, cells: i32| {
            let lowest = start + 1 - cells * zoom - centred;
            let highest = start + length - 1 - centred;
            wanted.max(lowest).min(highest)
        };
        canvas.pan = (
            kept(pan.0, centred.0, area.x, area.w, size.0),
            kept(pan.1, centred.1, area.y, area.h, size.1),
        );
        canvas
    }

    pub fn fit(area: Rect, size: (i32, i32)) -> Canvas {
        let zoom = (area.w / size.0.max(1)).min(area.h / size.1.max(1));
        Canvas::new(area, size, zoom, (0, 0))
    }

    pub fn origin(&self) -> (i32, i32) {
        (
            self.area.x + (self.area.w - self.size.0 * self.zoom).div_euclid(2) + self.pan.0,
            self.area.y + (self.area.h - self.size.1 * self.zoom).div_euclid(2) + self.pan.1,
        )
    }

    pub fn cell_at(&self, mouse: (f32, f32)) -> Option<(i32, i32)> {
        if !self.area.contains(mouse) {
            return None;
        }
        let origin = self.origin();
        let point = pixel_under(mouse);
        let cell = (
            (point.0 - origin.0).div_euclid(self.zoom),
            (point.1 - origin.1).div_euclid(self.zoom),
        );
        (cell.0 >= 0 && cell.1 >= 0 && cell.0 < self.size.0 && cell.1 < self.size.1).then_some(cell)
    }

    pub fn zoomed(&self, zoom: i32, mouse: (f32, f32)) -> Canvas {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let origin = self.origin();
        let point = pixel_under(mouse);
        let moved = (
            point.0 - ((point.0 - origin.0) * zoom).div_euclid(self.zoom),
            point.1 - ((point.1 - origin.1) * zoom).div_euclid(self.zoom),
        );
        let centred = Canvas {
            zoom,
            pan: (0, 0),
            ..*self
        }
        .origin();
        Canvas::new(
            self.area,
            self.size,
            zoom,
            (moved.0 - centred.0, moved.1 - centred.1),
        )
    }

    pub fn panned(&self, delta: (i32, i32)) -> Canvas {
        Canvas::new(
            self.area,
            self.size,
            self.zoom,
            (self.pan.0 + delta.0, self.pan.1 + delta.1),
        )
    }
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

pub(super) fn draw_checker(d: &mut impl RaylibDraw, rect: &Rect, cell: i32) {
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

pub(super) fn draw_image(d: &mut impl RaylibDraw, image: &RgbaImage, shown: Rectangle, zoom: f32) {
    for y in 0..image.height {
        for x in 0..image.width {
            let pixel = image.get(x, y);
            if pixel.a > 0 {
                d.draw_rectangle_rec(cell_rect((shown.x, shown.y), (x, y), zoom), color(pixel));
            }
        }
    }
}

pub(super) fn draw_pixels(
    d: &mut impl RaylibDraw,
    pixels: &[Pixel],
    width: u32,
    team: Team,
    origin: (f32, f32),
    zoom: f32,
) {
    for (index, pixel) in pixels.iter().enumerate() {
        if let Some(rgba) = pixel_color(*pixel, team) {
            let cell = (index as u32 % width, index as u32 / width);
            d.draw_rectangle_rec(cell_rect(origin, cell, zoom), color(rgba));
        }
    }
}

fn cell_rect(origin: (f32, f32), cell: (u32, u32), zoom: f32) -> Rectangle {
    Rectangle::new(
        origin.0 + cell.0 as f32 * zoom,
        origin.1 + cell.1 as f32 * zoom,
        zoom,
        zoom,
    )
}

pub(super) fn pixel_color(pixel: Pixel, team: Team) -> Option<Rgba> {
    let colors = team.colors();
    match pixel {
        Pixel::Clear => None,
        Pixel::Color(rgba) => Some(rgba),
        Pixel::TeamLight => Some(colors.light),
        Pixel::TeamBase => Some(colors.base),
        Pixel::TeamDark => Some(colors.dark),
    }
}

impl SpriteView {
    fn framing(&mut self, editor: &SpriteEditor, area: Rect) -> Canvas {
        let sprite = editor.sprite();
        let size = (sprite.width as i32, sprite.height as i32);
        if self.framed != editor.selected() {
            self.framed = editor.selected();
            self.camera = None;
        }
        match self.camera {
            Some((zoom, pan)) => Canvas::new(area, size, zoom, pan),
            None => Canvas::fit(area, size),
        }
    }

    fn navigate(&mut self, canvas: Canvas, input: &FrameInput) -> Canvas {
        let over = canvas.area.contains(input.mouse);
        let space = input.down.contains(&Key::Space);
        let mut moved = canvas;
        if over && input.wheel != 0.0 {
            moved = moved.zoomed(moved.zoom + input.wheel.signum() as i32, input.mouse);
        }
        if over && (input.middle_pressed || (space && input.left_pressed)) {
            self.grab = Some(pixel_under(input.mouse));
            if !input.middle_pressed {
                self.space_tap = false;
            }
        }
        if let Some(last) = self.grab {
            if input.middle_down || (space && input.left_down) {
                let point = pixel_under(input.mouse);
                moved = moved.panned((point.0 - last.0, point.1 - last.1));
                self.grab = Some(point);
            } else {
                self.grab = None;
            }
        }
        if moved != canvas {
            self.camera = Some((moved.zoom, moved.pan));
        }
        moved
    }

    fn stroke(&mut self, editor: &mut SpriteEditor, canvas: &Canvas, input: &FrameInput) {
        let target = (editor.selected(), editor.frame());
        if self.stroke.is_some_and(|started| started != target) {
            editor.end_stroke();
            self.stroke = None;
            self.last_pixel = None;
        }
        let hovered = canvas.cell_at(input.mouse);
        if input.left_pressed && canvas.area.contains(input.mouse) && self.grab.is_none() {
            editor.begin_stroke();
            self.stroke = Some(target);
            self.last_pixel = None;
        }
        if self.stroke.is_some() && input.left_down {
            match hovered {
                Some(cell) => {
                    let from = self.last_pixel.unwrap_or(cell);
                    for (x, y) in line_pixels(from, cell) {
                        editor.paint(x, y);
                    }
                    self.last_pixel = Some(cell);
                }
                None => self.last_pixel = None,
            }
        }
        if self.stroke.is_some() && !input.left_down {
            editor.end_stroke();
            self.stroke = None;
            self.last_pixel = None;
        }
        if input.right_pressed
            && let Some((x, y)) = hovered
        {
            editor.pick(x, y);
        }
    }

    pub(super) fn draw_canvas(
        &mut self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
        scale: i32,
    ) {
        let area = layout.canvas;
        let framing = self.framing(editor, area);
        let canvas = self.navigate(framing, input);
        self.stroke(editor, &canvas, input);
        let hovered = canvas.cell_at(input.mouse);
        let zoom = canvas.zoom;
        let origin = canvas.origin();
        let (width, height) = canvas.size;
        {
            let mut clip = d.begin_scissor_mode(area.x, area.y, area.w, area.h);
            clip.draw_rectangle_rec(bounds(&area), color(theme().button_hover));
            let shown = Rect {
                x: origin.0,
                y: origin.1,
                w: width * zoom,
                h: height * zoom,
            };
            draw_checker(&mut clip, &shown, (zoom / 2).max(1));
            let sprite = editor.sprite();
            draw_pixels(
                &mut clip,
                &sprite.frames[editor.frame()],
                sprite.width,
                self.team(),
                (origin.0 as f32, origin.1 as f32),
                zoom as f32,
            );
            if zoom >= GRID_MIN_ZOOM {
                for x in 0..=width {
                    clip.draw_rectangle(
                        origin.0 + x * zoom,
                        origin.1,
                        1,
                        height * zoom,
                        GRID_SHADE,
                    );
                }
                for y in 0..=height {
                    clip.draw_rectangle(origin.0, origin.1 + y * zoom, width * zoom, 1, GRID_SHADE);
                }
            }
            if let Some((x, y)) = hovered {
                let cell = Rectangle::new(
                    (origin.0 + x * zoom) as f32,
                    (origin.1 + y * zoom) as f32,
                    zoom as f32,
                    zoom as f32,
                );
                clip.draw_rectangle_lines_ex(cell, scale as f32, color(theme().accent));
            }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_view::layout::sprite_layout;

    const SCREENS: [((i32, i32), i32); 3] = [((800, 600), 1), ((1280, 720), 2), ((1920, 1080), 2)];
    const FONT_HEIGHT: i32 = 11;
    const AREA: Rect = Rect {
        x: 100,
        y: 50,
        w: 400,
        h: 300,
    };

    fn middle_of(canvas: &Canvas, cell: (i32, i32)) -> (f32, f32) {
        let origin = canvas.origin();
        let half = canvas.zoom as f32 / 2.0;
        (
            (origin.0 + cell.0 * canvas.zoom) as f32 + half,
            (origin.1 + cell.1 * canvas.zoom) as f32 + half,
        )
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
    fn every_corner_goes_to_the_screen_and_back_at_every_zoom() {
        let mut sizes: Vec<(i32, i32)> = sf_assets::sprite_files()
            .iter()
            .flat_map(|file| file.sprites.iter())
            .map(|sprite| (sprite.width as i32, sprite.height as i32))
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        for (screen, scale) in SCREENS {
            let area = sprite_layout(screen, scale, FONT_HEIGHT * scale).canvas;
            for size in &sizes {
                for zoom in MIN_ZOOM..=MAX_ZOOM {
                    for x in [0, size.0 - 1] {
                        for y in [0, size.1 - 1] {
                            let pan = (
                                size.0 * zoom / 2 - x * zoom - zoom / 2,
                                size.1 * zoom / 2 - y * zoom - zoom / 2,
                            );
                            let canvas = Canvas::new(area, *size, zoom, pan);
                            let mouse = middle_of(&canvas, (x, y));
                            assert_eq!(canvas.cell_at(mouse), Some((x, y)), "{size:?} {zoom}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_canvas_fits_by_default_and_the_zoom_stays_between_1_and_40() {
        assert_eq!(Canvas::fit(AREA, (16, 16)).zoom, 18);
        assert_eq!(Canvas::fit(AREA, (2, 2)).zoom, MAX_ZOOM);
        assert_eq!(Canvas::fit(AREA, (900, 900)).zoom, MIN_ZOOM);
        let canvas = Canvas::fit(AREA, (64, 24));
        assert_eq!(canvas.zoomed(99, (300.0, 200.0)).zoom, MAX_ZOOM);
        assert_eq!(canvas.zoomed(-3, (300.0, 200.0)).zoom, MIN_ZOOM);
    }

    #[test]
    fn zooming_keeps_the_cell_under_the_cursor() {
        let mut canvas = Canvas::fit(AREA, (64, 24));
        let mouse = (481.0, 201.0);
        let cell = canvas.cell_at(mouse);
        assert!(cell.is_some());
        for zoom in (canvas.zoom..=MAX_ZOOM).chain((MAX_ZOOM / 4..MAX_ZOOM).rev()) {
            canvas = canvas.zoomed(zoom, mouse);
            assert_eq!(canvas.cell_at(mouse), cell, "{zoom}");
        }
    }

    #[test]
    fn panning_scrolls_without_losing_the_sprite() {
        let canvas = Canvas::fit(AREA, (16, 16));
        let origin = canvas.origin();
        assert_eq!(
            canvas.panned((7, -5)).origin(),
            (origin.0 + 7, origin.1 - 5)
        );
        let (left, top) = canvas.panned((-10_000, -10_000)).origin();
        assert!(left + 16 * canvas.zoom > AREA.x && top + 16 * canvas.zoom > AREA.y);
        let (left, top) = canvas.panned((10_000, 10_000)).origin();
        assert!(left < AREA.x + AREA.w && top < AREA.y + AREA.h);
    }

    #[test]
    fn nothing_is_hovered_outside_the_area_or_the_sprite() {
        let canvas = Canvas::new(AREA, (64, 24), 40, (0, 0));
        assert_eq!(canvas.cell_at((99.0, 200.0)), None);
        assert_eq!(canvas.cell_at((300.0, 49.0)), None);
        let canvas = Canvas::fit(AREA, (16, 16));
        assert_eq!(canvas.cell_at((101.0, 51.0)), None);
    }
}
