use crate::layout::{DRAG_THRESHOLD, Rect};
use crate::list_scroll::{ScrollInput, first_row_at, page_first_row, thumb_rect};
use crate::nav::{Dir, ScrollWindow, Zone};

const GLIDE_SECONDS: f32 = 0.5;
const FASTEST_VIEWS_PER_SECOND: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageFrame {
    pub view: Rect,
    pub bar: Rect,
    pub bar_hit: Rect,
    pub content: i32,
    pub step: i32,
}

impl PageFrame {
    pub fn limit(&self) -> i32 {
        (self.content - self.view.h).max(0)
    }

    pub fn scrolls(&self) -> bool {
        self.limit() > 0
    }

    pub fn thumb(&self, offset: i32) -> Rect {
        let (content, view) = (self.content.max(0) as usize, self.view.h.max(0) as usize);
        thumb_rect(&self.bar, offset.max(0) as usize, content, view)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grab {
    at: (f32, f32),
    anchor: f32,
    moved: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageScroll {
    offset: f32,
    velocity: f32,
    glide_left: f32,
    bar_held: bool,
    grab: Option<Grab>,
    pinned: Option<usize>,
}

impl PageScroll {
    pub fn at(offset: i32) -> PageScroll {
        PageScroll {
            offset: offset.max(0) as f32,
            ..PageScroll::default()
        }
    }

    pub fn offset(&self) -> i32 {
        self.offset.round() as i32
    }

    pub fn pinned(&self) -> Option<usize> {
        self.pinned
    }

    pub fn jump_to_tab(&mut self, frame: &PageFrame, top: i32, tab: usize) {
        self.jump(frame, top);
        self.pinned = Some(tab);
    }

    pub fn step(&mut self, frame: &PageFrame, input: &ScrollInput, dt: f32) -> bool {
        self.turn_wheel(frame, input);
        self.hold_bar(frame, input);
        let dragged = self.drag(frame, input, dt);
        self.glide(frame, dt);
        self.offset = self.offset.clamp(0.0, frame.limit() as f32);
        dragged
    }

    fn turn_wheel(&mut self, frame: &PageFrame, input: &ScrollInput) {
        let over = frame.view.contains(input.pointer);
        let wheel = if over { input.wheel } else { 0.0 };
        let notches = wheel + input.pad_wheel;
        if notches != 0.0 {
            self.halt();
            self.pinned = None;
            self.move_to(frame, self.offset - notches.signum() * frame.step as f32);
        }
    }

    fn hold_bar(&mut self, frame: &PageFrame, input: &ScrollInput) {
        if !frame.scrolls() {
            self.bar_held = false;
            return;
        }
        let content = frame.content as usize;
        let view = frame.view.h as usize;
        if input.pressed && frame.bar_hit.contains(input.pointer) {
            self.halt();
            self.pinned = None;
            let thumb = frame.thumb(self.offset());
            let y = input.pointer.1;
            if y >= thumb.y as f32 && y < (thumb.y + thumb.h) as f32 {
                self.bar_held = true;
            } else {
                let paged = page_first_row(self.offset() as usize, content, view, y, &thumb);
                self.move_to(frame, paged as f32);
            }
        }
        if self.bar_held {
            if input.down {
                let at = first_row_at(&frame.bar, input.pointer.1, content, view);
                self.move_to(frame, at as f32);
            } else {
                self.bar_held = false;
            }
        }
    }

    fn drag(&mut self, frame: &PageFrame, input: &ScrollInput, dt: f32) -> bool {
        let inside = frame.view.contains(input.pointer) && !frame.bar_hit.contains(input.pointer);
        if input.pressed && inside && !input.locked && frame.scrolls() {
            self.halt();
            self.grab = Some(Grab {
                at: input.pointer,
                anchor: self.offset,
                moved: false,
            });
        }
        let Some(mut grab) = self.grab else {
            return false;
        };
        if input.down {
            let travelled = (input.pointer.0 - grab.at.0).hypot(input.pointer.1 - grab.at.1);
            grab.moved |= travelled > DRAG_THRESHOLD;
            if grab.moved {
                self.pinned = None;
                let before = self.offset;
                self.move_to(frame, grab.anchor + grab.at.1 - input.pointer.1);
                let fastest = FASTEST_VIEWS_PER_SECOND * frame.view.h as f32;
                self.velocity = if dt > 0.0 {
                    ((self.offset - before) / dt).clamp(-fastest, fastest)
                } else {
                    0.0
                };
            }
            self.grab = Some(grab);
        } else {
            self.grab = None;
            self.glide_left = GLIDE_SECONDS;
        }
        grab.moved
    }

    fn glide(&mut self, frame: &PageFrame, dt: f32) {
        if self.grab.is_some() || self.glide_left <= 0.0 {
            return;
        }
        let elapsed = dt.min(self.glide_left);
        let fading = self.glide_left / GLIDE_SECONDS;
        self.move_to(frame, self.offset + self.velocity * elapsed * fading);
        self.glide_left -= elapsed;
    }

    fn halt(&mut self) {
        self.velocity = 0.0;
        self.glide_left = 0.0;
    }

    fn move_to(&mut self, frame: &PageFrame, offset: f32) {
        self.offset = offset.clamp(0.0, frame.limit() as f32);
    }

    pub fn follow(&mut self, frame: &PageFrame, direction: Dir) {
        let step = match direction {
            Dir::Up => -frame.step,
            Dir::Down => frame.step,
            Dir::Left | Dir::Right => 0,
        };
        self.halt();
        if step != 0 {
            self.pinned = None;
        }
        self.move_to(frame, self.offset + step as f32);
    }

    pub fn jump(&mut self, frame: &PageFrame, top: i32) {
        self.halt();
        self.move_to(frame, top as f32);
    }

    pub fn reveal(&mut self, frame: &PageFrame, top: i32, height: i32) {
        let lowest = top + height - frame.view.h;
        let offset = self.offset().max(lowest).min(top);
        self.pinned = None;
        self.jump(frame, offset);
    }

    pub fn window(&self, frame: &PageFrame) -> ScrollWindow {
        ScrollWindow {
            area: Zone::from(&frame.view),
            up: self.offset() > 0,
            down: self.offset() < frame.limit(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    fn frame(content: i32) -> PageFrame {
        PageFrame {
            view: rect(0, 100, 200, 300),
            bar: rect(194, 100, 6, 300),
            bar_hit: rect(186, 100, 14, 300),
            content,
            step: 40,
        }
    }

    fn at(x: f32, y: f32) -> ScrollInput {
        ScrollInput {
            pointer: (x, y),
            ..ScrollInput::default()
        }
    }

    fn held(x: f32, y: f32, pressed: bool) -> ScrollInput {
        ScrollInput {
            pressed,
            down: true,
            ..at(x, y)
        }
    }

    fn wheel(notches: f32) -> ScrollInput {
        ScrollInput {
            wheel: notches,
            ..at(50.0, 200.0)
        }
    }

    #[test]
    fn the_wheel_moves_one_step_per_notch_within_bounds() {
        let mut scroll = PageScroll::default();
        let page = frame(400);
        scroll.step(&page, &wheel(1.0), DT);
        assert_eq!(scroll.offset(), 0);
        scroll.step(&page, &wheel(-1.0), DT);
        assert_eq!(scroll.offset(), 40);
        for _ in 0..9 {
            scroll.step(&page, &wheel(-1.0), DT);
        }
        assert_eq!(scroll.offset(), 100);
        let outside = ScrollInput {
            wheel: 1.0,
            ..at(500.0, 200.0)
        };
        scroll.step(&page, &outside, DT);
        assert_eq!(scroll.offset(), 100);
        let pad = ScrollInput {
            pad_wheel: 1.0,
            ..at(500.0, 200.0)
        };
        scroll.step(&page, &pad, DT);
        assert_eq!(scroll.offset(), 60);
    }

    fn swipe(scroll: &mut PageScroll, page: &PageFrame, dt: f32) -> bool {
        scroll.step(page, &held(50.0, 350.0, true), dt);
        scroll.step(page, &held(50.0, 300.0, false), dt);
        scroll.step(page, &at(50.0, 300.0), dt)
    }

    #[test]
    fn a_drag_follows_the_pointer_and_swallows_the_release() {
        let mut scroll = PageScroll::default();
        let page = frame(2000);
        assert!(!scroll.step(&page, &held(50.0, 350.0, true), 0.0));
        assert!(!scroll.step(&page, &held(51.0, 348.0, false), 0.0));
        assert_eq!(scroll.offset(), 0);
        assert!(scroll.step(&page, &held(50.0, 270.0, false), 0.0));
        assert_eq!(scroll.offset(), 80);
        assert!(scroll.step(&page, &at(50.0, 270.0), 0.0));
        assert!(!scroll.step(&page, &at(50.0, 270.0), 0.0));
        assert_eq!(scroll.offset(), 80);
    }

    #[test]
    fn the_momentum_dies_in_half_a_second_and_stays_bounded() {
        let mut scroll = PageScroll::default();
        let page = frame(100_000);
        swipe(&mut scroll, &page, DT);
        let released = scroll.offset();
        for _ in 0..40 {
            scroll.step(&page, &at(50.0, 300.0), DT);
        }
        let rest = scroll.offset();
        assert!(rest > released, "{rest} {released}");
        assert!(rest - released <= 2 * page.view.h, "{rest} {released}");
        scroll.step(&page, &at(50.0, 300.0), DT);
        assert_eq!(scroll.offset(), rest);
    }

    #[test]
    fn a_still_clock_gives_no_momentum() {
        let mut scroll = PageScroll::default();
        let page = frame(2000);
        swipe(&mut scroll, &page, 0.0);
        let released = scroll.offset();
        scroll.step(&page, &at(50.0, 300.0), 0.0);
        assert_eq!((released, scroll.offset()), (50, 50));
    }

    #[test]
    fn the_bar_is_grabbed_and_a_tap_beside_it_pages() {
        let mut scroll = PageScroll::default();
        let page = frame(900);
        scroll.step(&page, &held(190.0, 390.0, true), DT);
        assert_eq!(scroll.offset(), 299);
        scroll.step(&page, &at(190.0, 390.0), DT);
        scroll.jump(&page, 0);
        scroll.step(&page, &held(190.0, 105.0, true), DT);
        scroll.step(&page, &held(300.0, 900.0, false), DT);
        assert_eq!(scroll.offset(), 600);
    }

    #[test]
    fn a_pressed_tab_stays_pinned_until_the_page_is_scrolled_by_hand() {
        let page = frame(700);
        let mut scroll = PageScroll::default();
        scroll.jump_to_tab(&page, 5000, 3);
        assert_eq!(scroll.pinned(), Some(3));
        scroll.step(&page, &at(10.0, 200.0), DT);
        assert_eq!(scroll.pinned(), Some(3));
        scroll.step(&page, &wheel(-1.0), DT);
        assert_eq!(scroll.pinned(), None);
        scroll.jump_to_tab(&page, 0, 1);
        scroll.follow(&page, Dir::Down);
        assert_eq!(scroll.pinned(), None);
    }

    #[test]
    fn a_jump_lands_on_the_top_asked_within_bounds() {
        let mut scroll = PageScroll::default();
        let page = frame(900);
        scroll.jump(&page, 250);
        assert_eq!(scroll.offset(), 250);
        scroll.jump(&page, 5000);
        assert_eq!(scroll.offset(), 600);
        scroll.jump(&page, -5);
        assert_eq!(scroll.offset(), 0);
    }

    #[test]
    fn a_focused_card_is_brought_whole_into_the_view() {
        let mut scroll = PageScroll::default();
        let page = frame(900);
        scroll.reveal(&page, 280, 60);
        assert_eq!(scroll.offset(), 40);
        scroll.reveal(&page, 100, 60);
        assert_eq!(scroll.offset(), 40);
        scroll.reveal(&page, 10, 60);
        assert_eq!(scroll.offset(), 10);
    }

    #[test]
    fn keys_step_the_page_and_the_window_tells_what_is_hidden() {
        let mut scroll = PageScroll::default();
        let page = frame(360);
        let hidden = |scroll: &PageScroll| {
            let window = scroll.window(&page);
            (window.up, window.down)
        };
        assert_eq!(hidden(&scroll), (false, true));
        scroll.follow(&page, Dir::Down);
        assert_eq!((scroll.offset(), hidden(&scroll)), (40, (true, true)));
        scroll.follow(&page, Dir::Down);
        assert_eq!((scroll.offset(), hidden(&scroll)), (60, (true, false)));
        scroll.follow(&page, Dir::Left);
        scroll.follow(&page, Dir::Up);
        assert_eq!(scroll.offset(), 20);
    }

    #[test]
    fn a_page_that_fits_never_moves() {
        let mut scroll = PageScroll::default();
        let page = frame(200);
        scroll.step(&page, &wheel(-1.0), DT);
        swipe(&mut scroll, &page, DT);
        scroll.step(&page, &held(190.0, 390.0, true), DT);
        scroll.follow(&page, Dir::Down);
        scroll.jump(&page, 80);
        scroll.reveal(&page, 150, 60);
        assert_eq!(scroll.offset(), 0);
    }
}
