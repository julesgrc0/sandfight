use crate::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Ruler,
    Frame(usize),
    Edge(usize),
}

#[derive(Clone, Debug)]
pub(super) struct Strip {
    pub ruler: Rect,
    pub track: Rect,
    pub px: i32,
    pub scroll: i32,
    durations: Vec<u8>,
}

impl Strip {
    pub fn new(ruler: Rect, track: Rect, durations: &[u8], px: i32, scroll: i32) -> Strip {
        let mut strip = Strip {
            ruler,
            track,
            px: px.max(1),
            scroll: 0,
            durations: durations.to_vec(),
        };
        strip.scroll = scroll.clamp(0, strip.max_scroll());
        strip
    }

    pub fn frames(&self) -> usize {
        self.durations.len()
    }

    pub fn duration(&self, frame: usize) -> u8 {
        self.durations[frame]
    }

    pub fn start(&self, frame: usize) -> u32 {
        self.durations
            .iter()
            .take(frame)
            .map(|&ticks| u32::from(ticks))
            .sum()
    }

    pub fn total(&self) -> u32 {
        self.start(self.frames())
    }

    pub fn max_scroll(&self) -> i32 {
        (self.total() as i32 * self.px - self.track.w).max(0)
    }

    pub fn x_of(&self, tick: u32) -> i32 {
        self.track.x - self.scroll + tick as i32 * self.px
    }

    pub fn box_of(&self, frame: usize) -> Rect {
        Rect {
            x: self.x_of(self.start(frame)),
            y: self.track.y,
            w: i32::from(self.durations[frame]) * self.px,
            h: self.track.h,
        }
    }

    pub fn frame_at(&self, x: f32) -> usize {
        (0..self.frames())
            .find(|&frame| {
                let area = self.box_of(frame);
                x < (area.x + area.w) as f32
            })
            .unwrap_or_else(|| self.frames().saturating_sub(1))
    }

    pub fn hit(&self, mouse: (f32, f32), grab: i32) -> Option<Hit> {
        if self.ruler.contains(mouse) {
            return Some(Hit::Ruler);
        }
        if !self.track.contains(mouse) {
            return None;
        }
        let frame = self.frame_at(mouse.0);
        let area = self.box_of(frame);
        let right = (area.x + area.w) as f32;
        if mouse.0 >= right {
            return None;
        }
        if mouse.0 >= right - grab.min(area.w / 3).max(1) as f32 {
            Some(Hit::Edge(frame))
        } else {
            Some(Hit::Frame(frame))
        }
    }

    pub fn showing(&self, frame: usize) -> i32 {
        let left = self.start(frame) as i32 * self.px;
        let width = i32::from(self.durations[frame]) * self.px;
        let shown = if left < self.scroll {
            left
        } else if left + width > self.scroll + self.track.w {
            (left + width - self.track.w).min(left)
        } else {
            self.scroll
        };
        shown.clamp(0, self.max_scroll())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULER: Rect = Rect {
        x: 100,
        y: 0,
        w: 100,
        h: 10,
    };
    const TRACK: Rect = Rect {
        x: 100,
        y: 10,
        w: 100,
        h: 40,
    };

    fn strip(durations: &[u8], scroll: i32) -> Strip {
        Strip::new(RULER, TRACK, durations, 4, scroll)
    }

    #[test]
    fn each_frame_is_as_wide_as_its_duration() {
        let strip = strip(&[8, 4, 20], 0);
        assert_eq!(strip.total(), 32);
        assert_eq!((strip.box_of(0).x, strip.box_of(0).w), (100, 32));
        assert_eq!((strip.box_of(1).x, strip.box_of(1).w), (132, 16));
        assert_eq!((strip.box_of(2).x, strip.box_of(2).w), (148, 80));
    }

    #[test]
    fn the_scroll_stays_within_the_frames() {
        assert_eq!(strip(&[8, 4], 500).scroll, 0);
        assert_eq!(strip(&[8, 4, 20], 500).scroll, 28);
        assert_eq!(strip(&[8, 4, 20], -5).scroll, 0);
        assert_eq!(strip(&[8, 4, 20], 500).box_of(0).x, 72);
    }

    #[test]
    fn the_pointer_finds_the_ruler_a_frame_or_its_right_edge() {
        let strip = strip(&[8, 4, 20], 0);
        assert_eq!(strip.hit((110.0, 5.0), 3), Some(Hit::Ruler));
        assert_eq!(strip.hit((110.0, 20.0), 3), Some(Hit::Frame(0)));
        assert_eq!(strip.hit((130.0, 20.0), 3), Some(Hit::Edge(0)));
        assert_eq!(strip.hit((133.0, 20.0), 3), Some(Hit::Frame(1)));
        assert_eq!(strip.hit((99.0, 20.0), 3), None);
        assert_eq!(strip.hit((201.0, 20.0), 3), None);
        assert_eq!(strip.frame_at(0.0), 0);
        assert_eq!(strip.frame_at(140.0), 1);
        assert_eq!(strip.frame_at(900.0), 2);
    }

    #[test]
    fn a_one_tick_frame_keeps_a_body_to_grab() {
        let strip = strip(&[1, 8], 0);
        assert_eq!(strip.hit((101.0, 20.0), 6), Some(Hit::Frame(0)));
        assert_eq!(strip.hit((103.5, 20.0), 6), Some(Hit::Edge(0)));
    }

    #[test]
    fn showing_a_frame_scrolls_just_enough() {
        let narrow = strip(&[20, 20, 20], 0);
        assert_eq!(narrow.showing(0), 0);
        assert_eq!(narrow.showing(1), 60);
        assert_eq!(strip(&[20, 20, 20], 140).showing(0), 0);
        assert_eq!(strip(&[40, 8], 0).showing(0), 0);
    }
}
