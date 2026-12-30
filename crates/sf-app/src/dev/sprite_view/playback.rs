use crate::sprites::{ANIMATION_TICKS, timed_frame};

pub(super) const SPEEDS: [(f32, &str); 4] =
    [(0.25, "x0,25"), (0.5, "x0,5"), (1.0, "x1"), (2.0, "x2")];
pub(super) const DEFAULT_SPEED: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Loop,
    PingPong,
    Once,
}

impl Mode {
    pub fn next(self) -> Mode {
        match self {
            Mode::Loop => Mode::PingPong,
            Mode::PingPong => Mode::Once,
            Mode::Once => Mode::Loop,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Loop => "Boucle",
            Mode::PingPong => "Aller-retour",
            Mode::Once => "Une fois",
        }
    }
}

pub(super) fn span(range: Option<(usize, usize)>, frames: usize) -> (usize, usize) {
    let end = frames.max(1) - 1;
    let (first, last) = range.unwrap_or((0, end));
    (first.min(end), last.min(end).max(first.min(end)))
}

pub(super) fn marked_start(
    range: Option<(usize, usize)>,
    frames: usize,
    frame: usize,
) -> (usize, usize) {
    let (_, last) = span(range, frames);
    (frame, last.max(frame))
}

pub(super) fn marked_end(
    range: Option<(usize, usize)>,
    frames: usize,
    frame: usize,
) -> (usize, usize) {
    let (first, _) = span(range, frames);
    (first.min(frame), frame)
}

pub(super) fn sequence(mode: Mode, (first, last): (usize, usize)) -> Vec<usize> {
    let mut frames: Vec<usize> = (first..=last).collect();
    if mode == Mode::PingPong {
        frames.extend((first + 1..last).rev());
    }
    frames
}

fn timing_of(durations: &[u8], frames: &[usize]) -> Vec<u8> {
    frames
        .iter()
        .map(|&frame| durations.get(frame).copied().unwrap_or(1))
        .collect()
}

fn total(timing: &[u8]) -> u64 {
    timing.iter().map(|&ticks| u64::from(ticks)).sum()
}

pub(super) fn finished(durations: &[u8], range: (usize, usize), mode: Mode, ticks: u64) -> bool {
    mode == Mode::Once && ticks >= total(&timing_of(durations, &sequence(mode, range)))
}

pub(super) fn locate(
    durations: &[u8],
    range: (usize, usize),
    mode: Mode,
    ticks: u64,
) -> (usize, u32) {
    let frames = sequence(mode, range);
    let timing = timing_of(durations, &frames);
    let length = total(&timing).max(1);
    let ticks = if mode == Mode::Once {
        ticks.min(length - 1)
    } else {
        ticks % length
    };
    let step = timed_frame(ticks, &timing, frames.len(), ANIMATION_TICKS);
    let before = total(&timing[..step]);
    (frames[step], ticks.saturating_sub(before) as u32)
}

pub(super) fn start_of(durations: &[u8], range: (usize, usize), mode: Mode, frame: usize) -> u64 {
    let frames = sequence(mode, range);
    let step = frames.iter().position(|&shown| shown == frame).unwrap_or(0);
    total(&timing_of(durations, &frames[..step]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(mode: Mode, range: (usize, usize), ticks: &[u64]) -> Vec<usize> {
        ticks
            .iter()
            .map(|&tick| locate(&[2, 4, 2, 2], range, mode, tick).0)
            .collect()
    }

    #[test]
    fn a_loop_plays_the_range_again_and_again() {
        assert_eq!(
            shown(Mode::Loop, (0, 3), &[0, 2, 5, 6, 8, 10]),
            [0, 1, 1, 2, 3, 0]
        );
        assert_eq!(shown(Mode::Loop, (1, 2), &[0, 4, 6]), [1, 2, 1]);
        assert_eq!(locate(&[2, 4], (0, 1), Mode::Loop, 9), (1, 1));
    }

    #[test]
    fn once_stops_on_the_last_frame_of_the_range() {
        assert_eq!(shown(Mode::Once, (1, 2), &[0, 4, 6, 600]), [1, 2, 2, 2]);
        assert!(!finished(&[2, 4, 2, 2], (1, 2), Mode::Once, 5));
        assert!(finished(&[2, 4, 2, 2], (1, 2), Mode::Once, 6));
        assert!(!finished(&[2, 4, 2, 2], (1, 2), Mode::Loop, 600));
    }

    #[test]
    fn ping_pong_goes_back_without_repeating_the_ends() {
        assert_eq!(sequence(Mode::PingPong, (0, 3)), [0, 1, 2, 3, 2, 1]);
        assert_eq!(sequence(Mode::PingPong, (2, 3)), [2, 3]);
        assert_eq!(sequence(Mode::PingPong, (1, 1)), [1]);
        assert_eq!(
            shown(Mode::PingPong, (0, 2), &[0, 2, 6, 8, 12]),
            [0, 1, 2, 1, 0]
        );
    }

    #[test]
    fn playing_resumes_from_the_chosen_frame() {
        assert_eq!(start_of(&[2, 4, 2, 2], (1, 3), Mode::Loop, 2), 4);
        assert_eq!(start_of(&[2, 4, 2, 2], (1, 3), Mode::Loop, 0), 0);
    }

    #[test]
    fn modes_cycle_and_speeds_start_at_the_game_pace() {
        assert_eq!(Mode::Loop.next(), Mode::PingPong);
        assert_eq!(Mode::PingPong.next(), Mode::Once);
        assert_eq!(Mode::Once.next(), Mode::Loop);
        assert_eq!(SPEEDS[DEFAULT_SPEED].0, 1.0);
        assert_eq!(SPEEDS.map(|speed| speed.1), ["x0,25", "x0,5", "x1", "x2"]);
    }

    #[test]
    fn range_marks_stay_ordered_and_inside_the_sprite() {
        assert_eq!(span(None, 4), (0, 3));
        assert_eq!(span(Some((1, 9)), 4), (1, 3));
        assert_eq!(span(Some((7, 9)), 2), (1, 1));
        assert_eq!(marked_start(None, 4, 2), (2, 3));
        assert_eq!(marked_end(None, 4, 2), (0, 2));
        assert_eq!(marked_start(Some((0, 1)), 4, 3), (3, 3));
        assert_eq!(marked_end(Some((2, 3)), 4, 0), (0, 0));
    }
}
