use crate::bindings::{Action, SLOTS, displayable_glyph};
use crate::input::Key;
use crate::layout::Rect;

pub const PANEL_WIDTH: i32 = 400;
const MARGIN_TOP: i32 = 6;
const ROW: i32 = 16;
const GAP: i32 = 2;
const BAR_WIDTH: i32 = 6;
const LABEL_WIDTH: i32 = 140;
const MIN_THUMB: i32 = 8;
pub const WHEEL_ROWS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Controls,
}

pub const SETTINGS_TABS: [SettingsTab; 1] = [SettingsTab::Controls];

impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Controls => "Commandes",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub tab: SettingsTab,
    pub capture: Option<(Action, usize)>,
    pub first_row: usize,
    pub notice: Option<(String, f64)>,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState {
            tab: SettingsTab::Controls,
            capture: None,
            first_row: 0,
            notice: None,
        }
    }
}

impl SettingsState {
    pub fn notice_at(&self, now: f64) -> Option<&str> {
        self.notice
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(text, _)| text.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsLayout {
    pub scale: i32,
    pub title: Rect,
    pub tabs: Vec<Rect>,
    pub list: Rect,
    pub bar: Rect,
    pub row_pitch: i32,
    pub visible_rows: usize,
    pub notice: Rect,
    pub defaults: Rect,
    pub back: Rect,
    row_x: i32,
    row_width: i32,
}

pub fn settings_layout(screen: (i32, i32), scale: i32) -> SettingsLayout {
    let width = PANEL_WIDTH * scale;
    let x = ((screen.0 - width) / 2).max(0);
    let row = ROW * scale;
    let gap = GAP * scale;
    let pitch = row + gap;
    let title = Rect {
        x,
        y: MARGIN_TOP * scale,
        w: width,
        h: row,
    };
    let tab_y = title.y + pitch + gap * 2;
    let tab_width = (width - gap * (SETTINGS_TABS.len() as i32 - 1)) / SETTINGS_TABS.len() as i32;
    let tabs = (0..SETTINGS_TABS.len() as i32)
        .map(|index| Rect {
            x: x + index * (tab_width + gap),
            y: tab_y,
            w: tab_width,
            h: row,
        })
        .collect();
    let buttons_y = screen.1 - (MARGIN_TOP * scale + row);
    let half = (width - gap) / 2;
    let defaults = Rect {
        x,
        y: buttons_y,
        w: half,
        h: row,
    };
    let back = Rect {
        x: x + half + gap,
        y: buttons_y,
        w: half,
        h: row,
    };
    let notice = Rect {
        x,
        y: buttons_y - pitch,
        w: width,
        h: row,
    };
    let list_y = tab_y + pitch + gap * 2;
    let list_height = (notice.y - gap - list_y).max(pitch);
    let visible_rows = ((list_height / pitch) as usize).max(1);
    let bar_width = BAR_WIDTH * scale;
    let list = Rect {
        x,
        y: list_y,
        w: width,
        h: list_height,
    };
    let bar = Rect {
        x: x + width - bar_width,
        y: list_y,
        w: bar_width,
        h: list_height,
    };
    SettingsLayout {
        scale,
        title,
        tabs,
        list,
        bar,
        row_pitch: pitch,
        visible_rows,
        notice,
        defaults,
        back,
        row_x: x,
        row_width: width - bar_width - gap,
    }
}

impl SettingsLayout {
    pub fn row_rects(&self, visible_index: usize) -> (Rect, [Rect; SLOTS]) {
        let gap = GAP * self.scale;
        let y = self.list.y + visible_index as i32 * self.row_pitch;
        let label_width = LABEL_WIDTH * self.scale;
        let button_width = (self.row_width - label_width - gap * SLOTS as i32) / SLOTS as i32;
        let label = Rect {
            x: self.row_x,
            y,
            w: label_width,
            h: ROW * self.scale,
        };
        let first = Rect {
            x: self.row_x + label_width + gap,
            y,
            w: button_width,
            h: label.h,
        };
        let second = Rect {
            x: first.x + button_width + gap,
            ..first
        };
        (label, [first, second])
    }
}

pub fn clamp_first_row(first: usize, total: usize, visible: usize) -> usize {
    first.min(total.saturating_sub(visible))
}

pub fn scrolled(first: usize, wheel: f32, total: usize, visible: usize) -> usize {
    if wheel == 0.0 {
        return clamp_first_row(first, total, visible);
    }
    let moved = if wheel > 0.0 {
        first.saturating_sub(WHEEL_ROWS)
    } else {
        first + WHEEL_ROWS
    };
    clamp_first_row(moved, total, visible)
}

fn thumb_height(track: &Rect, total: usize, visible: usize) -> i32 {
    if total <= visible {
        return track.h;
    }
    (track.h * visible as i32 / total as i32).max(MIN_THUMB.min(track.h))
}

pub fn thumb_rect(track: &Rect, first: usize, total: usize, visible: usize) -> Rect {
    let height = thumb_height(track, total, visible);
    let hidden = total.saturating_sub(visible);
    let offset = if hidden == 0 {
        0
    } else {
        (track.h - height) * clamp_first_row(first, total, visible) as i32 / hidden as i32
    };
    Rect {
        x: track.x,
        y: track.y + offset,
        w: track.w,
        h: height,
    }
}

pub fn first_row_at(track: &Rect, mouse_y: f32, total: usize, visible: usize) -> usize {
    let hidden = total.saturating_sub(visible);
    let height = thumb_height(track, total, visible);
    let travel = (track.h - height).max(1) as f32;
    let ratio = ((mouse_y - track.y as f32 - height as f32 / 2.0) / travel).clamp(0.0, 1.0);
    (ratio * hidden as f32).round() as usize
}

pub fn captured(pressed: &[Key], typed: &[char]) -> Option<(Key, Option<char>)> {
    let key = pressed.iter().copied().find(|key| *key != Key::Escape)?;
    let glyph = typed
        .iter()
        .rev()
        .find_map(|character| displayable_glyph(key, *character));
    Some((key, glyph))
}

pub fn released_notice(released: &[Action]) -> Option<String> {
    released
        .first()
        .map(|action| format!("Touche retirée de {}", action.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [((i32, i32), i32); 4] = [
        ((640, 360), 1),
        ((800, 600), 1),
        ((1280, 720), 2),
        ((1920, 1080), 2),
    ];

    #[test]
    fn layout_fits_every_window_size() {
        for (screen, scale) in SIZES {
            let layout = settings_layout(screen, scale);
            assert!(layout.title.x >= 0);
            assert!(layout.list.x + layout.list.w <= screen.0);
            assert!(layout.back.y + layout.back.h <= screen.1);
            assert!(layout.list.y + layout.list.h <= layout.notice.y);
            assert!(layout.visible_rows >= 1);
            let last = layout.row_rects(layout.visible_rows - 1).1[1];
            assert!(last.y + last.h <= layout.list.y + layout.list.h);
            assert!(last.x + last.w <= layout.bar.x);
        }
    }

    #[test]
    fn slot_buttons_hold_the_longest_labels() {
        let layout = settings_layout((640, 360), 1);
        let (_, buttons) = layout.row_rects(0);
        assert!(buttons[0].w >= 100);
        assert!(buttons[0].x + buttons[0].w < buttons[1].x);
    }

    #[test]
    fn scroll_is_clamped_and_follows_the_wheel() {
        assert_eq!(scrolled(0, 1.0, 16, 10), 0);
        assert_eq!(scrolled(0, -1.0, 16, 10), 2);
        assert_eq!(scrolled(5, -1.0, 16, 10), 6);
        assert_eq!(scrolled(4, 1.0, 16, 10), 2);
        assert_eq!(scrolled(3, 0.0, 8, 10), 0);
    }

    #[test]
    fn thumb_covers_the_track_when_everything_fits() {
        let track = Rect {
            x: 0,
            y: 10,
            w: 6,
            h: 100,
        };
        assert_eq!(thumb_rect(&track, 0, 5, 10), track);
    }

    #[test]
    fn thumb_moves_along_the_track() {
        let track = Rect {
            x: 0,
            y: 10,
            w: 6,
            h: 100,
        };
        let top = thumb_rect(&track, 0, 20, 10);
        let bottom = thumb_rect(&track, 10, 20, 10);
        assert_eq!(top.y, 10);
        assert_eq!(top.h, 50);
        assert_eq!(bottom.y + bottom.h, 110);
    }

    #[test]
    fn dragging_the_bar_maps_to_rows() {
        let track = Rect {
            x: 0,
            y: 10,
            w: 6,
            h: 100,
        };
        assert_eq!(first_row_at(&track, 0.0, 20, 10), 0);
        assert_eq!(first_row_at(&track, 500.0, 20, 10), 10);
        assert_eq!(first_row_at(&track, 60.0, 20, 10), 5);
    }

    #[test]
    fn capture_takes_the_first_key_and_its_character() {
        assert_eq!(captured(&[], &['a']), None);
        assert_eq!(captured(&[Key::Escape], &[]), None);
        assert_eq!(
            captured(&[Key::Escape, Key::Q], &['a']),
            Some((Key::Q, Some('A')))
        );
        assert_eq!(captured(&[Key::Space], &[' ']), Some((Key::Space, None)));
        assert_eq!(captured(&[Key::F5], &[]), Some((Key::F5, None)));
    }

    #[test]
    fn notice_names_the_action_that_lost_the_key() {
        assert_eq!(released_notice(&[]), None);
        assert_eq!(
            released_notice(&[Action::Fire]),
            Some("Touche retirée de Tirer".to_string())
        );
    }

    #[test]
    fn notice_expires() {
        let state = SettingsState {
            notice: Some(("Salut".to_string(), 5.0)),
            ..SettingsState::default()
        };
        assert_eq!(state.notice_at(4.0), Some("Salut"));
        assert_eq!(state.notice_at(5.0), None);
    }
}
