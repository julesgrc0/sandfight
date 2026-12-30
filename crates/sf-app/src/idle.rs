use sf_game::Facing;

const BREATH_SECONDS: f32 = 2.4;
const PANTING_SECONDS: f32 = 1.2;
const BLINK_SECONDS: f32 = 0.12;
const BLINK_SHORTEST: f32 = 3.0;
const BLINK_SPREAD: f32 = 3.0;
const STILL_SECONDS: f32 = 8.0;
const LOOK_SECONDS: f32 = 0.8;
const SWEAT_EVERY_SECONDS: f32 = 3.5;
const SWEAT_SECONDS: f32 = 0.7;
const SWEAT_FALL_CELLS: f32 = 4.0;
const SHAKE_CELLS: f32 = 0.3;
const SHAKES_PER_SECOND: f32 = 16.0;
const PUFF_EVERY_SECONDS: f32 = 0.6;
const PUFF_SECONDS: f32 = 0.9;
const GLINT_EVERY_SECONDS: f32 = 4.0;
const GLINT_SECONDS: f32 = 0.4;
const GOLDEN_SHARE: f32 = 0.618_034;

pub fn phase_of(id: u8) -> f32 {
    (f32::from(id) * GOLDEN_SHARE).fract()
}

pub fn weary(hp: i32, full: i32) -> bool {
    hp * 4 < full
}

pub fn breath(id: u8, seconds: f32, weary: bool, animated: bool) -> usize {
    if !animated {
        return 0;
    }
    let period = if weary {
        PANTING_SECONDS
    } else {
        BREATH_SECONDS
    };
    usize::from((seconds / period + phase_of(id)).fract() >= 0.5)
}

pub fn blink_period(id: u8) -> f32 {
    BLINK_SHORTEST + BLINK_SPREAD * phase_of(id)
}

pub fn blinking(id: u8, seconds: f32, animated: bool) -> bool {
    let period = blink_period(id);
    animated && (seconds + phase_of(id) * period) % period >= period - BLINK_SECONDS
}

pub fn gaze(
    id: u8,
    (column, watched): (i32, Option<i32>),
    still_seconds: f32,
    animated: bool,
) -> Option<Facing> {
    if !animated {
        return None;
    }
    if still_seconds >= STILL_SECONDS {
        let into = (still_seconds + phase_of(id) * STILL_SECONDS) % STILL_SECONDS;
        if into < LOOK_SECONDS {
            return Some(Facing::Left);
        }
        if into < 2.0 * LOOK_SECONDS {
            return Some(Facing::Right);
        }
    }
    let watched = watched.filter(|&other| other != column)?;
    Some(if watched < column {
        Facing::Left
    } else {
        Facing::Right
    })
}

pub fn sweat_drop(id: u8, seconds: f32, weary: bool, animated: bool) -> Option<f32> {
    let into = (seconds + phase_of(id) * SWEAT_EVERY_SECONDS) % SWEAT_EVERY_SECONDS;
    (animated && weary && into < SWEAT_SECONDS).then(|| SWEAT_FALL_CELLS * into / SWEAT_SECONDS)
}

pub fn engine_shake(seconds: f32, animated: bool) -> f32 {
    if animated && (seconds * SHAKES_PER_SECOND) as u64 % 2 == 1 {
        SHAKE_CELLS
    } else {
        0.0
    }
}

pub fn exhaust_puffs(seconds: f32, animated: bool) -> impl Iterator<Item = f32> {
    let newest = seconds % PUFF_EVERY_SECONDS;
    (0..2)
        .map(move |puff| (newest + puff as f32 * PUFF_EVERY_SECONDS) / PUFF_SECONDS)
        .filter(move |&age| animated && age < 1.0)
}

pub fn glint(phase: f32, seconds: f32, animated: bool) -> Option<f32> {
    let into = (seconds + phase * GLINT_EVERY_SECONDS) % GLINT_EVERY_SECONDS;
    (animated && into < GLINT_SECONDS).then(|| into / GLINT_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times() -> impl Iterator<Item = f32> {
        (0..2400).map(|step| step as f32 / 100.0)
    }

    fn switches(values: impl Iterator<Item = usize>) -> usize {
        let values: Vec<usize> = values.collect();
        values.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    #[test]
    fn breathing_is_offset_per_unit_and_quicker_when_weary() {
        let calm = switches(times().map(|t| breath(0, t, false, true)));
        let panting = switches(times().map(|t| breath(0, t, true, true)));
        assert!((19..=20).contains(&calm), "{calm}");
        assert!((39..=40).contains(&panting), "{panting}");
        assert!(times().any(|t| breath(0, t, false, true) != breath(1, t, false, true)));
    }

    #[test]
    fn eyes_close_briefly_every_three_to_six_seconds() {
        for id in 0..16 {
            let period = blink_period(id);
            assert!((3.0..=6.0).contains(&period));
            let shut = times().filter(|&t| blinking(id, t, true)).count() as f32 / 100.0;
            let expected = 24.0 / period * 0.12;
            assert!((shut - expected).abs() < 0.15, "{id} {shut} {expected}");
        }
    }

    #[test]
    fn a_waiting_unit_watches_then_glances_around() {
        assert_eq!(gaze(0, (50, Some(10)), 0.0, true), Some(Facing::Left));
        assert_eq!(gaze(0, (50, Some(90)), 0.0, true), Some(Facing::Right));
        assert_eq!(gaze(0, (50, None), 7.9, true), None);
        assert_eq!(gaze(0, (50, Some(90)), 8.2, true), Some(Facing::Left));
        assert_eq!(gaze(0, (50, Some(10)), 9.0, true), Some(Facing::Right));
        assert_eq!(gaze(0, (50, Some(10)), 10.0, true), Some(Facing::Left));
    }

    #[test]
    fn still_units_glance_around_one_after_the_other() {
        let glances = |id| {
            (800..1600)
                .map(|step| gaze(id, (50, None), step as f32 / 100.0, true).is_some())
                .collect::<Vec<_>>()
        };
        let (first, second) = (glances(0), glances(1));
        assert!(first.iter().zip(&second).all(|(a, b)| !(*a && *b)));
        for looks in [first, second] {
            let starts = (0..looks.len())
                .filter(|&at| looks[at] && !looks[(at + looks.len() - 1) % looks.len()])
                .count();
            assert_eq!(starts, 1);
            let shown = looks.iter().filter(|&&looking| looking).count();
            assert!((158..=162).contains(&shown), "{shown}");
        }
        assert!((0..800).all(|step| gaze(1, (50, None), step as f32 / 100.0, true).is_none()));
    }

    #[test]
    fn weary_means_under_a_quarter_of_life() {
        assert!(weary(24, 100));
        assert!(!weary(25, 100));
        assert!(times().any(|t| sweat_drop(0, t, true, true).is_some()));
        assert!(times().all(|t| sweat_drop(0, t, false, true).is_none()));
    }

    #[test]
    fn engines_puff_and_crates_glint_now_and_then() {
        assert!(times().any(|t| engine_shake(t, true) > 0.0));
        assert!(times().all(|t| exhaust_puffs(t, true).count() >= 1));
        let shining = times().filter(|&t| glint(0.0, t, true).is_some()).count();
        assert!((200..=300).contains(&shining), "{shining}");
    }

    #[test]
    fn nothing_moves_without_animations() {
        for t in times() {
            assert_eq!(breath(3, t, true, false), 0);
            assert!(!blinking(3, t, false));
            assert_eq!(gaze(3, (50, Some(10)), t, false), None);
            assert_eq!(sweat_drop(3, t, true, false), None);
            assert_eq!(engine_shake(t, false), 0.0);
            assert_eq!(exhaust_puffs(t, false).count(), 0);
            assert_eq!(glint(0.3, t, false), None);
        }
    }
}
