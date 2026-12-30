use crate::dev::sprite_editor::MAX_FRAMES;
use crate::dialog::choice_layout;
use crate::layout::Rect;
use raylib::prelude::Rectangle;
use sf_assets::PALETTE;

pub(super) const SWATCH_COLUMNS: i32 = 6;
pub(super) const SWATCH_COUNT: usize = 4 + PALETTE.len();
const LEFT_WIDTH: i32 = 150;
const RIGHT_WIDTH: i32 = 124;
const PREVIEW_HEIGHT: i32 = 112;
pub(super) const PREVIEW_ZOOM: i32 = 4;
pub(super) const TOOL_COUNT: usize = 8;
pub(super) const OPTION_COUNT: usize = 10;
const WIDE_OPTIONS: usize = 3;
const WIDE_ROWS: i32 = 3;
const CARD_BORDER: i32 = 2;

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
    pub tools: [Rect; TOOL_COUNT],
    pub options: [Rect; OPTION_COUNT],
    pub team: [Rect; 3],
    pub look: [Rect; 3],
    pub preview: Rect,
    pub play: Rect,
    pub speeds: [Rect; 3],
    pub undo: Rect,
    pub redo: Rect,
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
            self.redo,
            self.save,
            self.status,
        ];
        rects.extend(self.frame_buttons);
        rects.extend(self.swatches.iter().copied());
        rects.extend(self.tools);
        rects.extend(self.options);
        rects.extend(self.team);
        rects.extend(self.look);
        rects.extend(self.speeds);
        rects
    }

    pub fn preview_stage(&self, scale: i32) -> Rect {
        let border = CARD_BORDER * scale;
        Rect {
            x: self.preview.x + border,
            y: self.preview.y + border,
            w: self.preview.w - 2 * border,
            h: self.preview.h - 2 * border,
        }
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
    let tools_top = top + row + gap;
    let tools = std::array::from_fn(|index| Rect {
        x: center_x + index as i32 * (row + gap),
        y: tools_top,
        w: row,
        h: row,
    });
    let options_top = tools_top + row + gap;
    let mut option_x = center_x;
    let options = std::array::from_fn(|index| {
        let w = if index < WIDE_OPTIONS {
            WIDE_ROWS * row
        } else {
            row
        };
        let rect = Rect {
            x: option_x,
            y: options_top,
            w,
            h: row,
        };
        option_x += w + gap;
        rect
    });
    let canvas_top = options_top + row + gap;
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
    let team = stepper(next_row(row), gap);
    let look = stepper(next_row(row), gap);
    let preview_room = bottom - look[0].y - look[0].h - gap - 2 * (row + gap);
    let preview = next_row(preview_room.min(PREVIEW_HEIGHT * scale));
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
    let history = split_row(next_row(row), 3, gap);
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
        tools,
        options,
        team,
        look,
        preview,
        play,
        speeds: [speed_rects[0], speed_rects[1], speed_rects[2]],
        undo: history[0],
        redo: history[1],
        save: history[2],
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
    let row = text + 6 * scale;
    let layout = choice_layout(screen, scale, row, row, 3);
    DialogLayout {
        card: layout.card,
        title: layout.title,
        buttons: [layout.buttons[0], layout.buttons[1], layout.buttons[2]],
    }
}

pub(crate) fn bounds(rect: &Rect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

pub fn fitted(area: Rect, size: (i32, i32), largest: i32) -> (Rectangle, f32) {
    let size = (size.0.max(1) as f32, size.1.max(1) as f32);
    let room = (area.w as f32 / size.0).min(area.h as f32 / size.1);
    let zoom = if room >= 1.0 {
        room.floor().min(largest.max(1) as f32)
    } else {
        room
    };
    let width = (size.0 * zoom).min(area.w as f32);
    let height = (size.1 * zoom).min(area.h as f32);
    let shown = Rectangle::new(
        area.x as f32 + ((area.w as f32 - width) / 2.0).floor(),
        area.y as f32 + ((area.h as f32 - height) / 2.0).floor(),
        width,
        height,
    );
    (shown, zoom)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [((i32, i32), i32); 3] = [((800, 600), 1), ((1280, 720), 2), ((1920, 1080), 2)];
    const FONT_HEIGHT: i32 = 11;

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.w > 0
            && rect.h > 0
            && rect.x >= 0
            && rect.y >= 0
            && rect.x + rect.w <= screen.0
            && rect.y + rect.h <= screen.1
    }

    fn contained(area: &Rect, shown: &Rectangle) -> bool {
        shown.x >= area.x as f32
            && shown.y >= area.y as f32
            && shown.x + shown.width <= (area.x + area.w) as f32
            && shown.y + shown.height <= (area.y + area.h) as f32
    }

    #[test]
    fn sprite_editor_layout_fits_the_three_screens() {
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
    fn fitted_uses_whole_zooms_when_the_sprite_fits_and_fractions_otherwise() {
        let area = Rect {
            x: 10,
            y: 20,
            w: 100,
            h: 50,
        };
        let (shown, zoom) = fitted(area, (16, 16), 8);
        assert_eq!(zoom, 3.0);
        assert_eq!(shown, Rectangle::new(36.0, 21.0, 48.0, 48.0));
        let (shown, zoom) = fitted(area, (4, 4), 8);
        assert_eq!(zoom, 8.0);
        assert!(contained(&area, &shown));
        let (shown, zoom) = fitted(area, (400, 50), 8);
        assert_eq!(zoom, 0.25);
        assert_eq!(shown, Rectangle::new(10.0, 38.0, 100.0, 12.5));
    }

    #[test]
    fn every_sprite_stays_inside_the_preview_and_the_thumbnails() {
        for (screen, scale) in SCREENS {
            let layout = sprite_layout(screen, scale, FONT_HEIGHT * scale);
            for sprite in sf_assets::sprite_files()
                .iter()
                .flat_map(|file| file.sprites.iter())
            {
                let size = (sprite.width as i32, sprite.height as i32);
                let preview = layout.preview_stage(scale);
                let (shown, _) = fitted(preview, size, PREVIEW_ZOOM * scale);
                assert!(contained(&preview, &shown), "{screen:?} {}", sprite.name);
                for index in 0..MAX_FRAMES {
                    let thumb = layout.thumb(index);
                    let (shown, _) = fitted(thumb, size, thumb.w);
                    assert!(contained(&thumb, &shown), "{screen:?} {}", sprite.name);
                }
            }
        }
    }
}
