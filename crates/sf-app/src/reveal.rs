use crate::anim::{clamp01, ease_out_back, ease_out_cubic};

pub const REVEAL_SECONDS: f32 = 0.22;
pub const RISE_PIXELS: i32 = 10;
pub const MENU_STAGGER_SECONDS: f32 = 0.035;
pub const SCREEN_FADE_SECONDS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealStyle {
    Cubic,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub age: f32,
    pub stagger: f32,
    pub style: RevealStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowReveal {
    pub offset: i32,
    pub alpha: f32,
}

impl Reveal {
    pub const DONE: Reveal = Reveal {
        age: f32::MAX,
        stagger: 0.0,
        style: RevealStyle::Cubic,
    };

    pub fn row(&self, index: usize, scale: i32) -> RowReveal {
        let progress = clamp01((self.age - index as f32 * self.stagger) / REVEAL_SECONDS);
        let eased = match self.style {
            RevealStyle::Cubic => ease_out_cubic(progress),
            RevealStyle::Back => ease_out_back(progress),
        };
        RowReveal {
            offset: ((1.0 - eased) * (RISE_PIXELS * scale) as f32).round() as i32,
            alpha: ease_out_cubic(progress),
        }
    }

    pub fn finished(&self, rows: usize) -> bool {
        self.age >= rows.saturating_sub(1) as f32 * self.stagger + REVEAL_SECONDS
    }
}

pub fn screen_fade_alpha(age: f32) -> f32 {
    1.0 - ease_out_cubic(age / SCREEN_FADE_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reveal(age: f32, stagger: f32) -> Reveal {
        Reveal {
            age,
            stagger,
            style: RevealStyle::Cubic,
        }
    }

    #[test]
    fn row_starts_low_and_transparent_then_lands_in_place() {
        let start = reveal(0.0, 0.0).row(0, 2);
        assert_eq!(start.offset, RISE_PIXELS * 2);
        assert_eq!(start.alpha, 0.0);
        let end = reveal(REVEAL_SECONDS, 0.0).row(0, 2);
        assert_eq!(
            end,
            RowReveal {
                offset: 0,
                alpha: 1.0
            }
        );
    }

    #[test]
    fn finished_reveal_is_neutral() {
        let done = Reveal::DONE.row(5, 3);
        assert_eq!(
            done,
            RowReveal {
                offset: 0,
                alpha: 1.0
            }
        );
    }

    #[test]
    fn rows_arrive_in_cascade() {
        let age = 0.1;
        let first = reveal(age, MENU_STAGGER_SECONDS).row(0, 1);
        let third = reveal(age, MENU_STAGGER_SECONDS).row(3, 1);
        assert!(first.alpha > third.alpha);
        assert!(first.offset <= third.offset);
        let waiting = reveal(0.0, MENU_STAGGER_SECONDS).row(4, 1);
        assert_eq!(waiting.alpha, 0.0);
    }

    #[test]
    fn offset_never_grows_with_time() {
        let mut previous = i32::MAX;
        for step in 0..=30 {
            let offset = reveal(step as f32 * 0.01, 0.0).row(0, 2).offset;
            assert!(offset <= previous);
            previous = offset;
        }
    }

    #[test]
    fn back_style_overshoots_above_the_final_position() {
        let back = Reveal {
            age: REVEAL_SECONDS * 0.7,
            stagger: 0.0,
            style: RevealStyle::Back,
        };
        assert!(back.row(0, 4).offset < 0);
        assert!(back.row(0, 4).alpha <= 1.0);
    }

    #[test]
    fn finished_waits_for_the_last_row() {
        let cascade = reveal(REVEAL_SECONDS, MENU_STAGGER_SECONDS);
        assert!(!cascade.finished(4));
        assert!(
            reveal(
                REVEAL_SECONDS + 4.0 * MENU_STAGGER_SECONDS,
                MENU_STAGGER_SECONDS
            )
            .finished(4)
        );
    }

    #[test]
    fn screen_fade_goes_from_opaque_to_clear() {
        assert_eq!(screen_fade_alpha(0.0), 1.0);
        assert!(screen_fade_alpha(0.1) > 0.0 && screen_fade_alpha(0.1) < 1.0);
        assert_eq!(screen_fade_alpha(SCREEN_FADE_SECONDS), 0.0);
        assert_eq!(screen_fade_alpha(5.0), 0.0);
    }
}
