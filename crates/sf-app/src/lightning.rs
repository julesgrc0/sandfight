use sf_core::hash32;

pub(crate) const ARC_SPREAD: f32 = 4.0;
const ARC_STEP: f32 = 5.0;
const ARC_REDRAW_TICKS: u64 = 3;
const SHOCK_BEAT_TICKS: u64 = 4;
const JITTER_TICKS: u64 = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShockLook {
    pub(crate) skeleton: Option<usize>,
    pub(crate) jitter: i32,
}

pub(crate) fn shock_look(tick: u64, animated: bool) -> ShockLook {
    if !animated {
        return ShockLook {
            skeleton: Some(0),
            jitter: 0,
        };
    }
    let beat = tick / SHOCK_BEAT_TICKS;
    ShockLook {
        skeleton: (beat % 2 == 1).then_some((beat / 2 % 2) as usize),
        jitter: if (tick / JITTER_TICKS).is_multiple_of(2) {
            -1
        } else {
            1
        },
    }
}

pub(crate) fn arc_seed(tick: u64, animated: bool) -> u32 {
    if animated {
        (tick / ARC_REDRAW_TICKS) as u32
    } else {
        0
    }
}

pub(crate) fn arc_points(from: (f32, f32), to: (f32, f32), seed: u32) -> Vec<(f32, f32)> {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0.hypot(along.1).max(f32::EPSILON);
    let normal = (-along.1 / length, along.0 / length);
    let pieces = (length / ARC_STEP).ceil().max(1.0) as u32;
    let bends = (1..pieces).map(|piece| {
        let done = piece as f32 / pieces as f32;
        let draw = (hash32(seed, piece, length as u32) % 1024) as f32 / 1023.0;
        let off = (2.0 * draw - 1.0) * ARC_SPREAD;
        (
            from.0 + along.0 * done + normal.0 * off,
            from.1 + along.1 * done + normal.1 * off,
        )
    });
    std::iter::once(from)
        .chain(bends)
        .chain(std::iter::once(to))
        .collect()
}

pub(crate) fn within_zone(
    center: (f32, f32),
    radius: f32,
    points: &[(f32, f32)],
) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|&(x, y)| {
            let (across, down) = (x - center.0, y - center.1);
            let distance = across.hypot(down);
            if distance <= radius {
                return (x, y);
            }
            let share = radius / distance;
            (center.0 + across * share, center.1 + down * share)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_joins_its_ends_and_breaks_in_between() {
        let (from, to) = ((10.0, 10.0), (40.0, 10.0));
        let arc = arc_points(from, to, 3);
        assert_eq!((arc.first(), arc.last()), (Some(&from), Some(&to)));
        assert!(arc.len() > 3);
        assert!(arc.iter().any(|point| point.1 != 10.0));
        assert!(arc.iter().all(|point| (point.1 - 10.0).abs() <= ARC_SPREAD));
    }

    #[test]
    fn points_outside_the_disc_come_back_to_its_edge() {
        let held = within_zone(
            (10.0, 10.0),
            5.0,
            &[(12.0, 10.0), (30.0, 10.0), (10.0, -10.0)],
        );
        assert_eq!(held, [(12.0, 10.0), (15.0, 10.0), (10.0, 5.0)]);
    }

    #[test]
    fn arcs_change_every_three_frames_and_freeze_without_animations() {
        assert_eq!(arc_seed(0, true), arc_seed(2, true));
        assert_ne!(arc_seed(2, true), arc_seed(3, true));
        assert_eq!(arc_seed(0, false), arc_seed(90, false));
    }

    #[test]
    fn a_shocked_unit_flickers_between_itself_and_its_skeleton() {
        let looks: Vec<Option<usize>> = (0..4)
            .map(|beat| shock_look(beat * SHOCK_BEAT_TICKS, true).skeleton)
            .collect();
        assert_eq!(looks, [None, Some(0), None, Some(1)]);
        assert_eq!(shock_look(0, true).jitter.abs(), 1);
        assert_ne!(shock_look(0, true).jitter, shock_look(2, true).jitter);
    }

    #[test]
    fn without_animations_the_skeleton_stands_still() {
        for tick in 0..40 {
            assert_eq!(
                shock_look(tick, false),
                ShockLook {
                    skeleton: Some(0),
                    jitter: 0
                }
            );
        }
    }
}
