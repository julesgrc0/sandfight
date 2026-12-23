use crate::bindings::{ALL_ACTIONS, Action, SLOTS, displayable_glyph};
use crate::compact_plan::{compact_plan, is_compact};
use crate::general_settings::{GENERAL_OPTIONS, GeneralOption};
use crate::graphics::{PRESETS, Preset, options};
use crate::input::Key;
use crate::layout::Rect;
use crate::menu_plan::MenuMetrics;
use crate::zoom_sensitivity::{SliderDrag, slider_parts};

pub const PANEL_WIDTH: i32 = 400;
const MARGIN_TOP: i32 = 6;
const ROW: i32 = 22;
const COARSE_ROW: i32 = 28;
const GAP: i32 = 2;
const FINE_BAR_WIDTH: i32 = 6;
const COARSE_BAR_WIDTH: i32 = 8;
pub const BAR_HIT_WIDTH: i32 = 16;
const LABEL_WIDTH: i32 = 140;
pub const OPTION_LABEL_WIDTH: i32 = 190;
const MIN_THUMB: i32 = 8;
pub const WHEEL_ROWS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Graphics,
    Keyboard,
    Gamepad,
}

pub const SETTINGS_TABS: [SettingsTab; 4] = [
    SettingsTab::General,
    SettingsTab::Graphics,
    SettingsTab::Keyboard,
    SettingsTab::Gamepad,
];

impl SettingsLayout {
    pub fn without_tab(mut self, hidden: SettingsTab) -> Self {
        let (Some(first), Some(last)) = (self.tabs.first(), self.tabs.last()) else {
            return self;
        };
        let (start, end) = (first.x, last.x + last.w);
        let gap = self
            .tabs
            .get(1)
            .map_or(0, |second| second.x - first.x - first.w);
        let count = SETTINGS_TABS.iter().filter(|tab| **tab != hidden).count() as i32;
        let width = (end - start - gap * (count - 1)) / count.max(1);
        let mut x = start;
        for (tab, rect) in SETTINGS_TABS.iter().zip(&mut self.tabs) {
            if *tab == hidden {
                rect.w = 0;
            } else {
                rect.x = x;
                rect.w = width;
                x += width + gap;
            }
        }
        self
    }
}

impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "Général",
            SettingsTab::Graphics => "Graphismes",
            SettingsTab::Keyboard => "Clavier",
            SettingsTab::Gamepad => "Manette",
        }
    }

    pub fn row_count(self, web: bool) -> usize {
        match self {
            SettingsTab::General => GENERAL_OPTIONS.len(),
            SettingsTab::Graphics => options(web).len(),
            SettingsTab::Keyboard | SettingsTab::Gamepad => ALL_ACTIONS.len(),
        }
    }

    pub fn has_presets(self) -> bool {
        self == SettingsTab::Graphics
    }

    pub fn has_options(self) -> bool {
        matches!(self, SettingsTab::General | SettingsTab::Graphics)
    }
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub tab: SettingsTab,
    pub capture: Option<(Action, usize)>,
    pub first_row: usize,
    pub notice: Option<(String, f64)>,
    pub bar_held: bool,
    pub drag: ListDrag,
    pub slider: SliderDrag,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState {
            tab: SettingsTab::General,
            capture: None,
            first_row: 0,
            notice: None,
            bar_held: false,
            drag: ListDrag::default(),
            slider: SliderDrag::default(),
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
    pub presets: Vec<Rect>,
    pub list: Rect,
    pub bar: Rect,
    pub bar_hit: Rect,
    pub row_pitch: i32,
    pub row: i32,
    pub visible_rows: usize,
    pub notice: Rect,
    pub defaults: Rect,
    pub back: Rect,
    pub compact: bool,
    pub total_rows: usize,
    pub row_offset: usize,
    block_bottom: i32,
    row_x: i32,
    row_width: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionRects {
    pub label: Rect,
    pub left: Rect,
    pub value: Rect,
    pub right: Rect,
}

impl SettingsLayout {
    pub fn shifted(mut self, dx: i32, dy: i32) -> SettingsLayout {
        let single = [
            &mut self.title,
            &mut self.list,
            &mut self.bar,
            &mut self.bar_hit,
            &mut self.notice,
            &mut self.defaults,
            &mut self.back,
        ];
        for rect in single
            .into_iter()
            .chain(self.tabs.iter_mut())
            .chain(self.presets.iter_mut())
        {
            if rect.w > 0 {
                *rect = rect.shifted(dx, dy);
            }
        }
        self.block_bottom += dy;
        self.row_x += dx;
        self
    }
}

pub fn settings_layout(
    tab: SettingsTab,
    screen: (i32, i32),
    scale: i32,
    coarse: bool,
    web: bool,
) -> SettingsLayout {
    if is_compact(screen, MenuMetrics { scale, coarse }) {
        return compact_layout(tab, screen, scale, coarse, web);
    }
    let tabs: Vec<(bool, usize)> = SETTINGS_TABS
        .iter()
        .map(|tab| (tab.has_presets(), tab.row_count(web)))
        .collect();
    build_layout(
        screen,
        scale,
        coarse,
        tab.has_presets(),
        tab.row_count(web),
        &tabs,
    )
}

fn compact_layout(
    tab: SettingsTab,
    screen: (i32, i32),
    scale: i32,
    coarse: bool,
    web: bool,
) -> SettingsLayout {
    let metrics = MenuMetrics { scale, coarse };
    let plan = compact_plan(screen, metrics, true, true);
    let gap = GAP * scale;
    let row = plan.back.h;
    let pitch = row + gap;
    let row_offset = usize::from(tab.has_presets());
    let total_rows = tab.row_count(web) + row_offset;
    let fitting = (plan.body.h / pitch).max(1) as usize;
    let visible_rows = total_rows.clamp(1, fitting);
    let tallest_rows = SETTINGS_TABS
        .iter()
        .map(|other| other.row_count(web) + usize::from(other.has_presets()))
        .max()
        .unwrap_or(1)
        .clamp(1, fitting);
    let block_height = plan.body.y + tallest_rows as i32 * pitch - plan.back.y;
    let shift = ((screen.1 - block_height) / 2 - plan.back.y).max(0);
    let list = Rect {
        x: plan.body.x,
        y: plan.body.y + shift,
        w: plan.body.w,
        h: visible_rows as i32 * pitch,
    };
    let tab_band = plan.tabs.map_or(plan.body, |tabs| Rect {
        x: tabs[0].x,
        y: tabs[0].y + shift,
        w: tabs[1].x + tabs[1].w - tabs[0].x,
        h: tabs[0].h,
    });
    let count = SETTINGS_TABS.len() as i32;
    let tab_width = (tab_band.w - gap * (count - 1)) / count;
    let tabs = (0..count)
        .map(|index| Rect {
            x: tab_band.x + index * (tab_width + gap),
            y: tab_band.y,
            w: tab_width,
            h: row,
        })
        .collect();
    let hit_width = BAR_HIT_WIDTH * scale;
    let bar_width = if coarse {
        COARSE_BAR_WIDTH
    } else {
        FINE_BAR_WIDTH
    } * scale;
    let bar_hit = Rect {
        x: list.x + list.w - hit_width,
        y: list.y,
        w: hit_width,
        h: list.h,
    };
    let bar = Rect {
        x: bar_hit.x + (hit_width - bar_width) / 2,
        y: list.y,
        w: bar_width,
        h: list.h,
    };
    let down = |rect: Rect| Rect {
        y: rect.y + shift,
        ..rect
    };
    SettingsLayout {
        scale,
        title: down(plan.title),
        tabs,
        presets: Vec::new(),
        list,
        bar,
        bar_hit,
        row_pitch: pitch,
        row,
        visible_rows,
        notice: down(plan.title),
        defaults: down(plan.action.unwrap_or(plan.title)),
        back: down(plan.back),
        block_bottom: plan.back.y + shift + block_height,
        compact: true,
        total_rows,
        row_offset,
        row_x: list.x,
        row_width: list.w - hit_width - gap,
    }
}

fn build_layout(
    screen: (i32, i32),
    scale: i32,
    coarse: bool,
    preset_row: bool,
    rows: usize,
    all_tabs: &[(bool, usize)],
) -> SettingsLayout {
    let gap = GAP * scale;
    let width = (PANEL_WIDTH * scale).min((screen.0 - 4 * gap).max(1));
    let x = ((screen.0 - width) / 2).max(0);
    let row = if coarse { COARSE_ROW } else { ROW } * scale;
    let pitch = row + gap;
    let margin = MARGIN_TOP * scale;
    let measure = |has_presets: bool, tab_rows: usize| {
        let presets = if has_presets { pitch + gap } else { 0 };
        let fixed = 2 * (pitch + 2 * gap) + presets + gap + pitch + row;
        let fitting = ((screen.1 - 2 * margin - fixed) / pitch).max(1) as usize;
        let visible = tab_rows.clamp(1, fitting);
        (presets, visible, fixed + visible as i32 * pitch)
    };
    let (_, visible_rows, _) = measure(preset_row, rows);
    let list_height = visible_rows as i32 * pitch;
    let tallest = all_tabs
        .iter()
        .map(|&(has_presets, tab_rows)| measure(has_presets, tab_rows).2)
        .max()
        .unwrap_or(0);
    let top = ((screen.1 - tallest) / 2).max(0);
    let title = Rect {
        x,
        y: top,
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
    let buttons_y = top + tallest - row;
    let notice_y = buttons_y - pitch;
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
        y: notice_y,
        w: width,
        h: row,
    };
    let mut list_y = tab_y + pitch + gap * 2;
    let presets = if preset_row {
        let count = PRESETS.len() as i32;
        let preset_width = (width - gap * (count - 1)) / count;
        let row_y = list_y;
        list_y += pitch + gap;
        (0..count)
            .map(|index| Rect {
                x: x + index * (preset_width + gap),
                y: row_y,
                w: preset_width,
                h: row,
            })
            .collect()
    } else {
        Vec::new()
    };
    let bar_width = if coarse {
        COARSE_BAR_WIDTH
    } else {
        FINE_BAR_WIDTH
    } * scale;
    let hit_width = BAR_HIT_WIDTH * scale;
    let list = Rect {
        x,
        y: list_y,
        w: width,
        h: list_height,
    };
    let bar_hit = Rect {
        x: x + width - hit_width,
        y: list_y,
        w: hit_width,
        h: list_height,
    };
    let bar = Rect {
        x: bar_hit.x + (hit_width - bar_width) / 2,
        y: list_y,
        w: bar_width,
        h: list_height,
    };
    SettingsLayout {
        scale,
        title,
        tabs,
        presets,
        list,
        bar,
        bar_hit,
        row_pitch: pitch,
        row,
        visible_rows,
        notice,
        defaults,
        back,
        block_bottom: back.y + back.h,
        compact: false,
        total_rows: rows,
        row_offset: 0,
        row_x: x,
        row_width: width - hit_width - gap,
    }
}

impl SettingsLayout {
    pub fn content(&self) -> Rect {
        if self.compact {
            return Rect {
                x: self.back.x,
                y: self.back.y,
                w: self.defaults.x + self.defaults.w - self.back.x,
                h: self.block_bottom - self.back.y,
            };
        }
        Rect {
            x: self.title.x,
            y: self.title.y,
            w: self.title.w,
            h: self.back.y + self.back.h - self.title.y,
        }
    }

    pub fn row_rects(&self, visible_index: usize) -> (Rect, [Rect; SLOTS]) {
        let gap = GAP * self.scale;
        let y = self.list.y + visible_index as i32 * self.row_pitch;
        let label_width = LABEL_WIDTH * self.scale;
        let button_width = (self.row_width - label_width - gap * SLOTS as i32) / SLOTS as i32;
        let label = Rect {
            x: self.row_x,
            y,
            w: label_width,
            h: self.row,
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

impl SettingsLayout {
    pub fn option_rects(&self, visible_index: usize) -> OptionRects {
        let gap = GAP * self.scale;
        let row = self.row;
        let y = self.list.y + visible_index as i32 * self.row_pitch;
        let label = Rect {
            x: self.row_x,
            y,
            w: OPTION_LABEL_WIDTH * self.scale,
            h: row,
        };
        let left = Rect {
            x: label.x + label.w + gap,
            y,
            w: row,
            h: row,
        };
        let right = Rect {
            x: self.row_x + self.row_width - row,
            y,
            w: row,
            h: row,
        };
        let value = Rect {
            x: left.x + left.w + gap,
            y,
            w: (right.x - gap - left.x - left.w - gap).max(1),
            h: row,
        };
        OptionRects {
            label,
            left,
            value,
            right,
        }
    }
}

pub fn zoom_slider_track(
    tab: SettingsTab,
    layout: &SettingsLayout,
    first_row: usize,
) -> Option<Rect> {
    if tab != SettingsTab::General {
        return None;
    }
    let index = GENERAL_OPTIONS
        .iter()
        .position(|option| *option == GeneralOption::ZoomSensitivity)?;
    let visible_index = index
        .checked_sub(first_row)
        .filter(|&row| row < layout.visible_rows)?;
    let value = layout.option_rects(visible_index).value;
    Some(slider_parts(&value, layout.scale).0)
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

pub fn cycle_preset(current: Preset, direction: i32) -> Preset {
    let count = PRESETS.len() as i32;
    let next = match PRESETS.iter().position(|preset| *preset == current) {
        Some(position) => (position as i32 + direction).rem_euclid(count),
        None if direction >= 0 => 0,
        None => count - 1,
    };
    PRESETS[next as usize]
}

pub fn page_first_row(
    first: usize,
    total: usize,
    visible: usize,
    tap_y: f32,
    thumb: &Rect,
) -> usize {
    let page = visible.saturating_sub(1).max(1);
    let moved = if tap_y < thumb.y as f32 {
        first.saturating_sub(page)
    } else {
        first + page
    };
    clamp_first_row(moved, total, visible)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListDrag {
    origin: Option<(f32, f32, usize)>,
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragStep {
    pub first_row: usize,
    pub dragged: bool,
}

pub struct DragInput {
    pub pointer: (f32, f32),
    pub pressed: bool,
    pub down: bool,
    pub in_list: bool,
    pub pitch: i32,
    pub first: usize,
    pub total: usize,
    pub visible: usize,
}

impl ListDrag {
    pub fn step(&mut self, input: &DragInput) -> DragStep {
        if input.pressed && input.in_list {
            self.origin = Some((input.pointer.0, input.pointer.1, input.first));
            self.moved = false;
        }
        let mut first_row = input.first;
        if let Some((x, y, anchor)) = self.origin
            && input.down
        {
            let travelled = (input.pointer.0 - x).hypot(input.pointer.1 - y);
            if travelled > crate::layout::DRAG_THRESHOLD {
                self.moved = true;
            }
            if self.moved {
                let rows = ((y - input.pointer.1) / input.pitch.max(1) as f32).round() as i64;
                let target = (anchor as i64 + rows).max(0) as usize;
                first_row = clamp_first_row(target, input.total, input.visible);
            }
        }
        let step = DragStep {
            first_row,
            dragged: self.origin.is_some() && self.moved,
        };
        if !input.down {
            *self = Self::default();
        }
        step
    }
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

    const SIZES: [((i32, i32), i32, bool); 7] = [
        ((640, 360), 1, false),
        ((800, 600), 1, false),
        ((1280, 720), 2, false),
        ((1920, 1080), 2, false),
        ((844, 390), 2, true),
        ((740, 360), 2, true),
        ((667, 375), 2, true),
    ];

    #[test]
    fn layout_fits_every_tab_and_window_size() {
        for tab in SETTINGS_TABS {
            for (screen, scale, coarse) in SIZES {
                let layout = settings_layout(tab, screen, scale, coarse, false);
                assert!(layout.title.x >= 0);
                assert!(layout.title.x + layout.title.w <= screen.0);
                assert!(layout.tabs.iter().all(|tab| tab.x + tab.w <= screen.0));
                if layout.compact {
                    assert!(layout.defaults.x + layout.defaults.w <= screen.0);
                } else {
                    assert!(layout.defaults.x + layout.defaults.w + layout.back.w <= screen.0);
                }
                assert!(layout.back.h >= if coarse { 44 } else { 0 });
                assert!(layout.list.x + layout.list.w <= screen.0);
                assert!(layout.back.y + layout.back.h <= screen.1);
                if !layout.compact {
                    assert!(layout.list.y + layout.list.h <= layout.notice.y);
                }
                assert!(
                    layout.visible_rows
                        >= if layout.compact {
                            layout.total_rows.min(4)
                        } else {
                            1
                        }
                );
                if tab.has_options() {
                    let last = layout.option_rects(layout.visible_rows - 1);
                    assert!(last.right.y + last.right.h <= layout.list.y + layout.list.h);
                    assert!(last.right.x + last.right.w <= layout.bar.x);
                    assert!(last.label.x + last.label.w < last.left.x);
                    assert!(last.left.x + last.left.w < last.value.x);
                    assert!(last.value.x + last.value.w < last.right.x);
                    assert!(last.value.w >= 40 * scale, "{tab:?} {screen:?}");
                } else {
                    let last = layout.row_rects(layout.visible_rows - 1).1[1];
                    assert!(last.y + last.h <= layout.list.y + layout.list.h);
                    assert!(last.x + last.w <= layout.bar.x);
                }
            }
        }
    }

    const PHONE_SIZES: [(i32, i32); 3] = [(844, 390), (740, 360), (667, 375)];

    #[test]
    fn compact_settings_show_at_least_four_rows() {
        for tab in SETTINGS_TABS {
            for screen in PHONE_SIZES {
                let layout = settings_layout(tab, screen, 2, true, false);
                assert!(layout.compact);
                assert!(
                    layout.visible_rows >= layout.total_rows.min(4),
                    "{tab:?} {screen:?} {}",
                    layout.visible_rows
                );
                let mut zones = vec![layout.back, layout.defaults, layout.title, layout.list];
                zones.extend(layout.tabs.iter().copied());
                for zone in &zones {
                    assert!(zone.x >= 0 && zone.y >= 0, "{tab:?} {screen:?} {zone:?}");
                    assert!(zone.x + zone.w <= screen.0, "{tab:?} {screen:?} {zone:?}");
                    assert!(zone.y + zone.h <= screen.1, "{tab:?} {screen:?} {zone:?}");
                }
                assert!(layout.back.y + layout.back.h <= layout.tabs[0].y);
                assert!(layout.tabs[0].y + layout.tabs[0].h <= layout.list.y);
                let last = layout.row_rects(layout.visible_rows - 1).1[1];
                assert!(last.y + last.h <= layout.list.y + layout.list.h);
                assert!(last.x + last.w <= layout.bar_hit.x);
            }
        }
    }

    #[test]
    fn compact_settings_keep_back_left_and_defaults_right() {
        for tab in SETTINGS_TABS {
            for screen in PHONE_SIZES {
                let layout = settings_layout(tab, screen, 2, true, false);
                assert!(layout.back.x < screen.0 / 2);
                assert!(layout.defaults.x > screen.0 / 2);
                assert_eq!(layout.back.y, layout.defaults.y);
                assert!(layout.back.x + layout.back.w <= layout.title.x);
                assert!(layout.title.x + layout.title.w <= layout.defaults.x);
            }
        }
    }

    #[test]
    fn preset_row_cycles_presets() {
        use crate::graphics::GraphicsSettings;
        let mut graphics = GraphicsSettings::for_preset(Preset::Balanced, false);
        let start = graphics.preset;
        for _ in 0..PRESETS.len() {
            let next = cycle_preset(graphics.preset, 1);
            graphics.choose_preset(next, false);
            assert_eq!(graphics.preset, next);
        }
        assert_eq!(graphics.preset, start);
        assert_eq!(cycle_preset(Preset::Economy, -1), Preset::Ultra);
        assert_eq!(cycle_preset(Preset::Custom, 1), Preset::Economy);
        assert_eq!(cycle_preset(Preset::Custom, -1), Preset::Ultra);
        assert_eq!(
            cycle_preset(cycle_preset(Preset::Quality, 1), -1),
            Preset::Quality
        );
    }

    #[test]
    fn bar_hit_area_is_sixteen_units() {
        for tab in SETTINGS_TABS {
            for (screen, scale, coarse) in SIZES {
                let layout = settings_layout(tab, screen, scale, coarse, false);
                let hit = layout.bar_hit;
                assert_eq!(hit.w, 16 * scale);
                assert_eq!(hit.h, layout.bar.h);
                let visible = if coarse { 8 } else { 6 } * scale;
                assert_eq!(layout.bar.w, visible);
                assert_eq!(
                    layout.bar.x - hit.x,
                    hit.x + hit.w - (layout.bar.x + layout.bar.w)
                );
                assert!(layout.list.x + layout.list.w >= hit.x + hit.w);
                let last = layout.row_rects(0).1[1];
                assert!(last.x + last.w <= hit.x);
            }
        }
    }

    #[test]
    fn track_tap_pages_toward_the_tap() {
        let thumb = Rect {
            x: 0,
            y: 40,
            w: 8,
            h: 20,
        };
        assert_eq!(page_first_row(10, 40, 8, 100.0, &thumb), 17);
        assert_eq!(page_first_row(10, 40, 8, 5.0, &thumb), 3);
        assert_eq!(page_first_row(2, 40, 8, 5.0, &thumb), 0);
        assert_eq!(page_first_row(30, 40, 8, 100.0, &thumb), 32);
    }

    fn drag_input(pointer: (f32, f32), pressed: bool, down: bool, first: usize) -> DragInput {
        DragInput {
            pointer,
            pressed,
            down,
            in_list: true,
            pitch: 24,
            first,
            total: 30,
            visible: 6,
        }
    }

    #[test]
    fn drag_in_list_scrolls_by_rows() {
        let mut drag = ListDrag::default();
        let press = drag.step(&drag_input((50.0, 200.0), true, true, 4));
        assert_eq!(
            press,
            DragStep {
                first_row: 4,
                dragged: false
            }
        );
        let small = drag.step(&drag_input((50.0, 196.0), false, true, 4));
        assert!(!small.dragged);
        let up = drag.step(&drag_input((50.0, 128.0), false, true, 4));
        assert_eq!(
            up,
            DragStep {
                first_row: 7,
                dragged: true
            }
        );
        let down = drag.step(&drag_input((50.0, 272.0), false, true, 7));
        assert_eq!(
            down,
            DragStep {
                first_row: 1,
                dragged: true
            }
        );
        let release = drag.step(&drag_input((50.0, 272.0), false, false, 1));
        assert!(release.dragged);
        let idle = drag.step(&drag_input((50.0, 272.0), false, false, 1));
        assert!(!idle.dragged);
    }

    #[test]
    fn tap_in_list_is_not_a_drag() {
        let mut drag = ListDrag::default();
        drag.step(&drag_input((50.0, 200.0), true, true, 4));
        let release = drag.step(&drag_input((52.0, 201.0), false, false, 4));
        assert!(!release.dragged);
        assert_eq!(release.first_row, 4);
    }

    #[test]
    fn settings_card_stays_on_screen() {
        for tab in SETTINGS_TABS {
            for (screen, scale, coarse) in SIZES {
                let layout = settings_layout(tab, screen, scale, coarse, false);
                let metrics = crate::menu_plan::MenuMetrics { scale, coarse };
                let card = crate::menu_plan::card_around(layout.content(), &metrics, screen);
                assert!(card.x >= 0 && card.y >= 0);
                assert!(card.x + card.w <= screen.0 && card.y + card.h <= screen.1);
                assert!(card.x <= layout.title.x && card.y <= layout.title.y);
                assert!(card.y + card.h >= layout.back.y + layout.back.h);
            }
        }
    }

    #[test]
    fn settings_panel_is_centered_for_every_tab_and_size() {
        let screens: [((i32, i32), bool); 9] = [
            ((1280, 720), false),
            ((1920, 1080), false),
            ((800, 600), false),
            ((640, 360), false),
            ((390, 844), true),
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
            ((1024, 768), true),
        ];
        for tab in SETTINGS_TABS {
            for web in [false, true] {
                for (screen, coarse) in screens {
                    let scale = crate::layout::ui_scale(screen, coarse);
                    let layout = settings_layout(tab, screen, scale, coarse, web);
                    let content = layout.content();
                    let left = content.x;
                    let right = screen.0 - content.x - content.w;
                    let above = content.y;
                    let below = screen.1 - content.y - content.h;
                    assert!(
                        (left - right).abs() <= 1,
                        "{tab:?} {screen:?} {left} {right}"
                    );
                    assert!(
                        (above - below).abs() <= 1,
                        "{tab:?} {screen:?} {above} {below}"
                    );
                }
            }
        }
    }

    #[test]
    fn settings_card_hugs_its_rows_and_stays_centered() {
        for tab in SETTINGS_TABS {
            for web in [false, true] {
                for (screen, scale, coarse) in SIZES {
                    let layout = settings_layout(tab, screen, scale, coarse, web);
                    if layout.compact {
                        continue;
                    }
                    let rows = tab.row_count(web);
                    let pitch = layout.row_pitch;
                    let bottom = layout.back.y + layout.back.h;
                    let tallest = SETTINGS_TABS
                        .iter()
                        .map(|other| {
                            let other_layout = settings_layout(*other, screen, scale, coarse, web);
                            other_layout.back.y + other_layout.back.h - other_layout.title.y
                        })
                        .max()
                        .unwrap();
                    let is_tallest = bottom - layout.title.y == tallest;
                    if layout.visible_rows < rows {
                        assert!(
                            screen.1 - bottom <= MARGIN_TOP * scale + pitch,
                            "{tab:?} {screen:?}"
                        );
                    } else {
                        assert_eq!(layout.list.h, rows as i32 * pitch, "{tab:?} {screen:?}");
                        let above = layout.title.y;
                        let below = screen.1 - bottom;
                        if is_tallest {
                            assert!((above - below).abs() <= 1, "{tab:?} {screen:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tabs_stay_at_the_same_height() {
        for web in [false, true] {
            for (screen, scale, coarse) in SIZES {
                let layouts: Vec<_> = SETTINGS_TABS
                    .iter()
                    .map(|tab| settings_layout(*tab, screen, scale, coarse, web))
                    .collect();
                for layout in &layouts {
                    assert_eq!(layout.title.y, layouts[0].title.y, "{screen:?} {web}");
                    for (index, tab) in layout.tabs.iter().enumerate() {
                        assert_eq!(tab.y, layouts[0].tabs[index].y, "{screen:?} {web}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_tab_shares_the_height_of_the_tallest_panel() {
        let general = settings_layout(SettingsTab::General, (1280, 720), 2, false, false);
        let keyboard = settings_layout(SettingsTab::Keyboard, (1280, 720), 2, false, false);
        assert_eq!(general.content(), keyboard.content());
        assert!(general.list.h + 4 * general.row_pitch <= keyboard.list.h);
    }

    #[test]
    fn only_the_graphics_tab_has_presets() {
        for tab in SETTINGS_TABS {
            for (screen, scale, coarse) in SIZES {
                let layout = settings_layout(tab, screen, scale, coarse, false);
                if tab == SettingsTab::Graphics && layout.compact {
                    assert!(layout.presets.is_empty());
                    assert_eq!(layout.row_offset, 1);
                } else if tab == SettingsTab::Graphics {
                    assert_eq!(layout.presets.len(), PRESETS.len());
                    for preset in &layout.presets {
                        assert!(preset.x >= layout.list.x);
                        assert!(preset.x + preset.w <= layout.list.x + layout.list.w);
                        assert!(preset.y + preset.h <= layout.list.y);
                    }
                    assert!(layout.visible_rows >= if coarse { 4 } else { 3 });
                } else {
                    assert!(layout.presets.is_empty());
                }
            }
        }
    }

    #[test]
    fn every_tab_has_a_label_and_rows() {
        let labels: Vec<_> = SETTINGS_TABS.iter().map(|tab| tab.label()).collect();
        assert_eq!(labels, ["Général", "Graphismes", "Clavier", "Manette"]);
        assert_eq!(SettingsTab::General.row_count(false), 6);
        assert_eq!(SettingsTab::Graphics.row_count(false), 9);
        assert_eq!(SettingsTab::Graphics.row_count(true), 8);
        assert_eq!(SettingsTab::Keyboard.row_count(false), ALL_ACTIONS.len());
        assert_eq!(SettingsTab::Gamepad.row_count(false), ALL_ACTIONS.len());
        assert_eq!(SettingsState::default().tab, SettingsTab::General);
    }

    #[test]
    fn slot_buttons_hold_the_longest_labels() {
        let layout = settings_layout(SettingsTab::Keyboard, (640, 360), 1, false, false);
        let (_, buttons) = layout.row_rects(0);
        assert!(buttons[0].w >= 100);
        assert!(buttons[0].x + buttons[0].w < buttons[1].x);
    }

    #[test]
    fn the_zoom_slider_follows_its_row() {
        let layout = settings_layout(SettingsTab::General, (1280, 720), 2, false, false);
        let track = zoom_slider_track(SettingsTab::General, &layout, 0).unwrap();
        assert_eq!(track.y, layout.option_rects(1).value.y);
        let scrolled = zoom_slider_track(SettingsTab::General, &layout, 1).unwrap();
        assert_eq!(scrolled.y, layout.option_rects(0).value.y);
        assert_eq!(zoom_slider_track(SettingsTab::General, &layout, 2), None);
        assert_eq!(zoom_slider_track(SettingsTab::Graphics, &layout, 0), None);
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

    #[test]
    fn a_hidden_tab_leaves_its_room_to_the_others() {
        for (screen, scale, coarse) in [((1280, 720), 2, false), ((844, 390), 1, true)] {
            let full = settings_layout(SettingsTab::General, screen, scale, coarse, false);
            let band_end = full.tabs[3].x + full.tabs[3].w;
            let start = full.tabs[0].x;
            let narrow = full.tabs[0].w;
            let layout = full.without_tab(SettingsTab::Keyboard);
            assert_eq!(layout.tabs.len(), SETTINGS_TABS.len());
            assert_eq!(layout.tabs[2].w, 0);
            let shown = [layout.tabs[0], layout.tabs[1], layout.tabs[3]];
            assert_eq!(shown[0].x, start);
            assert!(shown.iter().all(|tab| tab.w > narrow));
            assert!(shown[0].x + shown[0].w < shown[1].x);
            assert!(shown[1].x + shown[1].w < shown[2].x);
            assert!(shown[2].x + shown[2].w <= band_end);
            assert!(band_end - (shown[2].x + shown[2].w) < 3);
        }
    }
}
