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
pub(super) const AID_COUNT: usize = 9;
const AID_UNITS: [i32; AID_COUNT] = [1, 3, 1, 2, 2, 1, 2, 2, 2];
const HELP_COLUMNS: i32 = 2;
const WIDE_OPTIONS: usize = 3;
const WIDE_ROWS: i32 = 3;
const SPEED_COUNT: usize = 4;
const TRACK_ROWS: i32 = 2;
const MODE_ROWS: i32 = 5;
const DURATION_ROWS: i32 = 3;
const ALL_ROWS: i32 = 4;
const CARD_BORDER: i32 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteLayout {
    pub list: Rect,
    pub row: i32,
    pub visible_rows: usize,
    pub back: Rect,
    pub readout: Rect,
    pub canvas: Rect,
    pub ruler: Rect,
    pub track: Rect,
    pub frame_buttons: [Rect; 5],
    pub shorter: Rect,
    pub duration: Rect,
    pub longer: Rect,
    pub all_durations: Rect,
    pub swatches: Vec<Rect>,
    pub tools: [Rect; TOOL_COUNT],
    pub options: [Rect; OPTION_COUNT],
    pub aids: [Rect; AID_COUNT],
    pub team: [Rect; 3],
    pub look: [Rect; 3],
    pub preview: Rect,
    pub play: Rect,
    pub mode: Rect,
    pub range_start: Rect,
    pub range_end: Rect,
    pub range_clear: Rect,
    pub speeds: [Rect; SPEED_COUNT],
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
            self.ruler,
            self.track,
            self.shorter,
            self.duration,
            self.longer,
            self.all_durations,
            self.preview,
            self.play,
            self.mode,
            self.range_start,
            self.range_end,
            self.range_clear,
            self.undo,
            self.redo,
            self.save,
            self.status,
        ];
        rects.extend(self.frame_buttons);
        rects.extend(self.swatches.iter().copied());
        rects.extend(self.tools);
        rects.extend(self.options);
        rects.extend(self.aids);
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
    let transport_row = button_row - gap - row;
    let mut frame_x = center_x;
    let mut frame_slot = |w: i32| {
        let rect = Rect {
            x: frame_x,
            y: button_row,
            w,
            h: row,
        };
        frame_x += w + gap;
        rect
    };
    let frame_buttons = std::array::from_fn(|_| frame_slot(row));
    let shorter = frame_slot(row);
    let duration = frame_slot(DURATION_ROWS * row);
    let longer = frame_slot(row);
    let all_durations = frame_slot(ALL_ROWS * row);
    let mut transport_x = center_x;
    let mut transport_slot = |w: i32| {
        let rect = Rect {
            x: transport_x,
            y: transport_row,
            w,
            h: row,
        };
        transport_x += w + gap;
        rect
    };
    let play = transport_slot(row);
    let mode = transport_slot(MODE_ROWS * row);
    let range_start = transport_slot(2 * row);
    let range_end = transport_slot(2 * row);
    let range_clear = transport_slot(row);
    let speeds = std::array::from_fn(|_| transport_slot(2 * row));
    let track = Rect {
        x: center_x,
        y: transport_row - gap - TRACK_ROWS * row,
        w: center_w,
        h: TRACK_ROWS * row,
    };
    let ruler = Rect {
        x: center_x,
        y: track.y - text - 2 * scale,
        w: center_w,
        h: text + 2 * scale,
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
    let aids_top = options_top + row + gap;
    let mut aid_x = center_x;
    let aids = std::array::from_fn(|index| {
        let rect = Rect {
            x: aid_x,
            y: aids_top,
            w: AID_UNITS[index] * row,
            h: row,
        };
        aid_x += rect.w + gap;
        rect
    });
    let canvas_top = aids_top + row + gap;
    let canvas = Rect {
        x: center_x,
        y: canvas_top,
        w: center_w,
        h: ruler.y - gap - canvas_top,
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
    let preview_room = bottom - look[0].y - look[0].h - gap - (row + gap);
    let preview = next_row(preview_room.min(PREVIEW_HEIGHT * scale));
    let history = split_row(next_row(row), 3, gap);
    SpriteLayout {
        list,
        row,
        visible_rows: (list.h / row).max(1) as usize,
        back,
        readout,
        canvas,
        ruler,
        track,
        frame_buttons,
        shorter,
        duration,
        longer,
        all_durations,
        swatches,
        tools,
        options,
        aids,
        team,
        look,
        preview,
        play,
        mode,
        range_start,
        range_end,
        range_clear,
        speeds,
        undo: history[0],
        redo: history[1],
        save: history[2],
        status,
    }
}

pub(super) fn preview_split(stage: Rect, game: (i32, i32), gap: i32) -> (Rect, Rect) {
    let beside = game.0.max(stage.h / 4) + gap;
    if beside <= stage.w / 2 {
        let large = Rect {
            w: stage.w - beside - gap,
            ..stage
        };
        let small = Rect {
            x: stage.x + stage.w - beside,
            w: beside,
            ..stage
        };
        (large, small)
    } else {
        let below = (game.1 + gap).min(stage.h / 2);
        let large = Rect {
            h: stage.h - below - gap,
            ..stage
        };
        let small = Rect {
            y: stage.y + stage.h - below,
            h: below,
            ..stage
        };
        (large, small)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HelpLayout {
    pub card: Rect,
    pub title: Rect,
    pub rows: Vec<(Rect, Rect)>,
}

pub(super) fn help_layout(screen: (i32, i32), scale: i32, text: i32, count: usize) -> HelpLayout {
    let gap = 2 * scale;
    let padding = 6 * scale;
    let row = text + 2 * scale;
    let lines = (count as i32 + HELP_COLUMNS - 1) / HELP_COLUMNS;
    let width = (screen.0 - 2 * padding).min(560 * scale);
    let height = 2 * padding + row + gap + lines * row;
    let card = Rect {
        x: (screen.0 - width) / 2,
        y: (screen.1 - height) / 2,
        w: width,
        h: height,
    };
    let title = Rect {
        x: card.x + padding,
        y: card.y + padding,
        w: card.w - 2 * padding,
        h: row,
    };
    let column = (title.w - padding) / HELP_COLUMNS;
    let key = column * 2 / 5;
    let rows = (0..count as i32)
        .map(|index| {
            let x = title.x + (index / lines) * (column + padding);
            let y = title.y + row + gap + (index % lines) * row;
            let keys = Rect {
                x,
                y,
                w: key,
                h: row,
            };
            let label = Rect {
                x: x + key + gap,
                y,
                w: column - key - gap,
                h: row,
            };
            (keys, label)
        })
        .collect();
    HelpLayout { card, title, rows }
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
    use crate::dev::sprite_editor::MAX_FRAMES;
    use crate::dev::sprite_view::strip::Strip;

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
    fn the_help_fits_the_three_screens_without_overlap() {
        for (screen, scale) in SCREENS {
            let text = FONT_HEIGHT * scale;
            let layout = help_layout(screen, scale, text, 23);
            assert!(inside(&layout.card, screen), "{screen:?} {:?}", layout.card);
            let mut rects = vec![layout.title];
            rects.extend(layout.rows.iter().flat_map(|&(keys, label)| [keys, label]));
            for (index, rect) in rects.iter().enumerate() {
                assert!(rect.h >= text);
                assert!(rect.x >= layout.card.x && rect.y >= layout.card.y);
                assert!(rect.x + rect.w <= layout.card.x + layout.card.w);
                assert!(rect.y + rect.h <= layout.card.y + layout.card.h);
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn the_game_size_preview_sits_beside_or_under_the_large_one() {
        let stage = Rect {
            x: 10,
            y: 10,
            w: 100,
            h: 80,
        };
        let (large, small) = preview_split(stage, (20, 30), 2);
        assert_eq!((small.y, small.h), (stage.y, stage.h));
        assert!(small.w >= 20 && !large.intersects(&small));
        let (large, small) = preview_split(stage, (160, 30), 2);
        assert_eq!((small.x, small.w), (stage.x, stage.w));
        assert!(small.h >= 30 && !large.intersects(&small));
        assert_eq!(small.y + small.h, stage.y + stage.h);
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
                let strip = Strip::new(layout.ruler, layout.track, &[8; MAX_FRAMES], 4 * scale, 0);
                for index in 0..MAX_FRAMES {
                    let thumb = strip.box_of(index);
                    let (shown, _) = fitted(thumb, size, thumb.w);
                    assert!(contained(&thumb, &shown), "{screen:?} {}", sprite.name);
                }
            }
        }
    }
}
