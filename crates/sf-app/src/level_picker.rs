use crate::layout::Rect;
use crate::menu_plan::MenuMetrics;
use crate::tutorial_layout::CardFace;
use sf_game::tutorial::Level;
use sf_lang::{fill, tr};

const PAD: i32 = 6;
const GAP: i32 = 3;
const COLUMN_WIDTH: i32 = 220;
const ROW_WIDTH: i32 = 360;
const COLUMN_LEVEL: i32 = 26;
const ROW_LEVEL: i32 = 40;
const SQUARE: i32 = 3;
const FREE_SECONDS: u32 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickerLayout {
    pub card: Rect,
    pub title: Rect,
    pub close: Rect,
    pub levels: [Rect; 3],
}

impl PickerLayout {
    pub fn shifted(self, dx: i32, dy: i32) -> PickerLayout {
        PickerLayout {
            card: self.card.shifted(dx, dy),
            title: self.title.shifted(dx, dy),
            close: self.close.shifted(dx, dy),
            levels: self.levels.map(|rect| rect.shifted(dx, dy)),
        }
    }

    pub fn is_outside(&self, (x, y): (i32, i32)) -> bool {
        let card = self.card;
        x < card.x || x >= card.x + card.w || y < card.y || y >= card.y + card.h
    }
}

pub fn picker_layout(screen: (i32, i32), metrics: &MenuMetrics) -> PickerLayout {
    let scale = metrics.scale;
    let (width, height) = (screen.0 / scale, screen.1 / scale);
    let header = metrics.button();
    let column_level = header.max(COLUMN_LEVEL);
    let column = 2 * PAD + header + GAP + 3 * column_level + 2 * GAP;
    let stacked = column <= height - 2 * GAP;
    let (wide, tall) = if stacked {
        (COLUMN_WIDTH, column)
    } else {
        let row = header.max(ROW_LEVEL);
        (ROW_WIDTH, 2 * PAD + header + GAP + row)
    };
    let w = wide.min(width - 2 * GAP);
    let card = Rect {
        x: (width - w) / 2,
        y: (height - tall) / 2,
        w,
        h: tall,
    };
    let close = Rect {
        x: card.x + card.w - PAD - header,
        y: card.y + PAD,
        w: header,
        h: header,
    };
    let title = Rect {
        x: card.x + PAD,
        w: close.x - GAP - card.x - PAD,
        ..close
    };
    let top = close.y + header + GAP;
    let inner = card.w - 2 * PAD;
    let levels = [0, 1, 2].map(|index| {
        if stacked {
            Rect {
                x: card.x + PAD,
                y: top + index * (column_level + GAP),
                w: inner,
                h: column_level,
            }
        } else {
            let each = (inner - 2 * GAP) / 3;
            Rect {
                x: card.x + PAD + index * (each + GAP),
                y: top,
                w: each,
                h: header.max(ROW_LEVEL),
            }
        }
    });
    PickerLayout {
        card: card.scaled(scale),
        title: title.scaled(scale),
        close: close.scaled(scale),
        levels: levels.map(|rect| rect.scaled(scale)),
    }
}

pub fn focus_index(level: Level) -> usize {
    1 + level as usize
}

pub fn level_squares(body: &Rect, face: CardFace, scale: i32) -> [Rect; 3] {
    let step = (SQUARE + 1) * scale;
    let side = SQUARE * scale;
    [0, 1, 2].map(|index| {
        let (x, y) = match face {
            CardFace::Tall => (body.x + 2 * scale + index * step, body.y + 2 * scale),
            CardFace::Wide => (
                body.x + body.w - step,
                body.y + (body.h - 3 * step + scale) / 2 + index * step,
            ),
        };
        Rect {
            x,
            y,
            w: side,
            h: side,
        }
    })
}

pub fn turns_text(turns: u8) -> String {
    match turns {
        1 => tr("1 tour").to_string(),
        _ => fill(tr("{0} tours"), &[&turns]),
    }
}

pub fn constraints(ammo: i8, turns: Option<u8>, wind: i32, seconds: u32) -> String {
    let mut parts = Vec::new();
    match ammo {
        1 => parts.push(tr("1 munition").to_string()),
        2.. => parts.push(fill(tr("{0} munitions"), &[&ammo])),
        _ => {}
    }
    parts.extend(turns.map(turns_text));
    if wind != 0 {
        parts.push(tr("Vent").to_string());
    }
    if seconds < FREE_SECONDS {
        parts.push(fill(tr("{0} s"), &[&seconds]));
    }
    if parts.is_empty() {
        return tr("Sans contrainte").to_string();
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{safe_area, ui_scale};
    use crate::safe_layout::layout_cases as cases;

    #[test]
    fn the_panel_stays_on_every_screen_without_overlap() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            let metrics = MenuMetrics {
                scale: ui_scale((area.w, area.h), coarse),
                coarse,
            };
            let layout = picker_layout((area.w, area.h), &metrics);
            let card = layout.card;
            assert!(card.x >= 0 && card.y >= 0, "{screen:?} {card:?}");
            assert!(card.x + card.w <= area.w, "{screen:?} {card:?}");
            assert!(card.y + card.h <= area.h, "{screen:?} {card:?}");
            let mut parts = vec![layout.title, layout.close];
            parts.extend(layout.levels);
            for (index, rect) in parts.iter().enumerate() {
                assert!(rect.x >= card.x && rect.y >= card.y, "{screen:?} {rect:?}");
                assert!(rect.x + rect.w <= card.x + card.w, "{screen:?} {rect:?}");
                assert!(rect.y + rect.h <= card.y + card.h, "{screen:?} {rect:?}");
                for other in &parts[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
            for rect in layout.levels {
                assert!(rect.h >= metrics.button() * metrics.scale, "{screen:?}");
            }
        }
    }

    #[test]
    fn a_tap_outside_the_panel_closes_it() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: false,
        };
        let layout = picker_layout((1280, 720), &metrics);
        assert!(layout.is_outside((0, 0)));
        assert!(!layout.is_outside((640, 360)));
    }

    #[test]
    fn the_focus_goes_to_the_level_after_the_close_button() {
        assert_eq!(Level::ALL.map(focus_index), [1, 2, 3]);
    }

    #[test]
    fn a_card_shows_three_squares_inside_itself() {
        let body = Rect {
            x: 10,
            y: 20,
            w: 200,
            h: 100,
        };
        for face in [CardFace::Tall, CardFace::Wide] {
            let squares = level_squares(&body, face, 2);
            for (index, square) in squares.iter().enumerate() {
                assert_eq!(square.w, square.h);
                assert!(square.x >= body.x && square.x + square.w <= body.x + body.w);
                assert!(square.y >= body.y && square.y + square.h <= body.y + body.h);
                for other in &squares[index + 1..] {
                    assert!(!square.intersects(other));
                }
            }
        }
    }

    #[test]
    fn each_constraint_of_a_mission_is_named() {
        assert_eq!(constraints(-1, None, 0, 180), "Sans contrainte");
        assert_eq!(constraints(1, None, 0, 180), "1 munition");
        assert_eq!(constraints(-1, Some(3), -5, 180), "3 tours, Vent");
        assert_eq!(constraints(-1, Some(1), 0, 180), "1 tour");
        assert_eq!(constraints(2, None, -3, 60), "2 munitions, Vent, 60 s");
    }
}
