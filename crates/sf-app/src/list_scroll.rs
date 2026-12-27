use crate::layout::Rect;
use crate::nav::{Dir, ScrollWindow, Zone};

const MIN_THUMB: i32 = 8;
pub const WHEEL_ROWS: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListScroll {
    pub first_row: usize,
    bar_held: bool,
    drag: ListDrag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListFrame {
    pub list: Rect,
    pub bar: Rect,
    pub bar_hit: Rect,
    pub pitch: i32,
    pub total: usize,
    pub visible: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollInput {
    pub pointer: (f32, f32),
    pub pressed: bool,
    pub down: bool,
    pub wheel: f32,
    pub pad_wheel: f32,
    pub touch: bool,
    pub locked: bool,
}

impl ListScroll {
    pub fn step(&mut self, frame: &ListFrame, input: &ScrollInput) -> bool {
        let total = frame.total;
        let visible = frame.visible;
        let mut first_row = self.first_row;
        if frame.list.contains(input.pointer) {
            first_row = scrolled(first_row, input.wheel, total, visible);
        }
        if input.pad_wheel != 0.0 {
            first_row = scrolled(first_row, input.pad_wheel, total, visible);
        }
        if total > visible {
            let thumb = thumb_rect(&frame.bar, first_row, total, visible);
            if input.pressed && frame.bar_hit.contains(input.pointer) {
                let on_thumb = input.pointer.1 >= thumb.y as f32
                    && input.pointer.1 < (thumb.y + thumb.h) as f32;
                if on_thumb {
                    self.bar_held = true;
                } else {
                    first_row = page_first_row(first_row, total, visible, input.pointer.1, &thumb);
                }
            }
            if self.bar_held {
                if input.down {
                    first_row = first_row_at(&frame.bar, input.pointer.1, total, visible);
                } else {
                    self.bar_held = false;
                }
            }
        }
        let mut list_dragged = false;
        if input.touch && total > visible {
            let step = self.drag.step(&DragInput {
                pointer: input.pointer,
                pressed: input.pressed,
                down: input.down,
                in_list: !input.locked
                    && frame.list.contains(input.pointer)
                    && !frame.bar_hit.contains(input.pointer),
                pitch: frame.pitch,
                first: first_row,
                total,
                visible,
            });
            if step.dragged {
                first_row = step.first_row;
            }
            list_dragged = step.dragged;
        }
        self.first_row = clamp_first_row(first_row, total, visible);
        list_dragged
    }

    pub fn follow(&mut self, frame: &ListFrame, direction: Dir) {
        let next = match direction {
            Dir::Up => self.first_row.saturating_sub(1),
            Dir::Down => self.first_row + 1,
            Dir::Left | Dir::Right => self.first_row,
        };
        self.first_row = clamp_first_row(next, frame.total, frame.visible);
    }

    pub fn window(&self, frame: &ListFrame) -> ScrollWindow {
        ScrollWindow {
            area: Zone::from(&frame.list),
            up: self.first_row > 0,
            down: self.first_row + frame.visible < frame.total,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> ListFrame {
        ListFrame {
            list: Rect {
                x: 0,
                y: 0,
                w: 200,
                h: 144,
            },
            bar: Rect {
                x: 188,
                y: 0,
                w: 8,
                h: 144,
            },
            bar_hit: Rect {
                x: 184,
                y: 0,
                w: 16,
                h: 144,
            },
            pitch: 24,
            total: 30,
            visible: 6,
        }
    }

    fn pointer_at(x: f32, y: f32) -> ScrollInput {
        ScrollInput {
            pointer: (x, y),
            ..ScrollInput::default()
        }
    }

    #[test]
    fn the_wheel_scrolls_only_over_the_list() {
        let mut scroll = ListScroll::default();
        let outside = ScrollInput {
            wheel: -1.0,
            ..pointer_at(300.0, 50.0)
        };
        assert!(!scroll.step(&frame(), &outside));
        assert_eq!(scroll.first_row, 0);
        let inside = ScrollInput {
            wheel: -1.0,
            ..pointer_at(50.0, 50.0)
        };
        scroll.step(&frame(), &inside);
        assert_eq!(scroll.first_row, WHEEL_ROWS);
        let pad = ScrollInput {
            pad_wheel: -1.0,
            ..pointer_at(300.0, 50.0)
        };
        scroll.step(&frame(), &pad);
        assert_eq!(scroll.first_row, 2 * WHEEL_ROWS);
        scroll.reset();
        assert_eq!(scroll, ListScroll::default());
    }

    #[test]
    fn holding_the_bar_follows_the_pointer() {
        let mut scroll = ListScroll::default();
        let press = ScrollInput {
            pressed: true,
            down: true,
            ..pointer_at(190.0, 5.0)
        };
        scroll.step(&frame(), &press);
        assert_eq!(scroll.first_row, 0);
        let bottom = ScrollInput {
            down: true,
            ..pointer_at(300.0, 500.0)
        };
        scroll.step(&frame(), &bottom);
        assert_eq!(scroll.first_row, 24);
        scroll.step(&frame(), &pointer_at(190.0, 0.0));
        assert_eq!(scroll.first_row, 24);
        let later = ScrollInput {
            down: true,
            ..pointer_at(50.0, 0.0)
        };
        scroll.step(&frame(), &later);
        assert_eq!(scroll.first_row, 24);
    }

    #[test]
    fn a_tap_beside_the_thumb_moves_one_page() {
        let mut scroll = ListScroll::default();
        let below = ScrollInput {
            pressed: true,
            down: true,
            ..pointer_at(190.0, 130.0)
        };
        scroll.step(&frame(), &below);
        assert_eq!(scroll.first_row, 5);
        scroll.step(&frame(), &pointer_at(190.0, 130.0));
        let above = ScrollInput {
            pressed: true,
            down: true,
            ..pointer_at(190.0, 1.0)
        };
        scroll.step(&frame(), &above);
        assert_eq!(scroll.first_row, 0);
    }

    fn swipe_up(touch: bool, locked: bool) -> (ListScroll, bool) {
        let mut scroll = ListScroll::default();
        let press = ScrollInput {
            pressed: true,
            down: true,
            touch,
            locked,
            ..pointer_at(50.0, 130.0)
        };
        scroll.step(&frame(), &press);
        let moved = ScrollInput {
            down: true,
            touch,
            locked,
            ..pointer_at(50.0, 58.0)
        };
        let dragged = scroll.step(&frame(), &moved);
        (scroll, dragged)
    }

    #[test]
    fn a_finger_drags_the_list_only_on_touch_screens() {
        let (touched, dragged) = swipe_up(true, false);
        assert!(dragged);
        assert_eq!(touched.first_row, 3);
        let (clicked, dragged) = swipe_up(false, false);
        assert!(!dragged);
        assert_eq!(clicked.first_row, 0);
    }

    #[test]
    fn a_locked_list_ignores_the_finger() {
        let (scroll, dragged) = swipe_up(true, true);
        assert!(!dragged);
        assert_eq!(scroll.first_row, 0);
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
}
