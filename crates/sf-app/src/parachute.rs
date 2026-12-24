use crate::battle_view::parachute_open;
use sf_game::Motion;
use sf_game::tuning::TICKS_PER_SECOND;
use std::f32::consts::TAU;

pub const SWAY_SECONDS: f32 = 2.4;
const CANOPY_REACH: f32 = 2.0;
const CANOPY_DIP: f32 = 0.5;
const PHASE_SPREAD: f32 = 0.381966;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub canopy: (f32, f32),
    pub load: (f32, f32),
}

pub fn sway(tick: u64, phase: u8, animated: bool) -> Sway {
    if !animated {
        return Sway {
            canopy: (0.0, 0.0),
            load: (0.0, 0.0),
        };
    }
    let period = (SWAY_SECONDS * TICKS_PER_SECOND as f32).round() as u64;
    let turns = (tick % period) as f32 / period as f32 + f32::from(phase) * PHASE_SPREAD;
    let swing = (turns.fract() * TAU).sin();
    let aside = CANOPY_REACH * swing;
    Sway {
        canopy: (aside, CANOPY_DIP * swing * swing),
        load: (-aside / 2.0, 0.0),
    }
}

pub fn canopy_visible(motion: Motion, alive: bool, top_y: i32, bay_row: i32) -> bool {
    alive && motion == Motion::Parachute && parachute_open(top_y, bay_row)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn period() -> u64 {
        (SWAY_SECONDS * TICKS_PER_SECOND as f32).round() as u64
    }

    #[test]
    fn the_canopy_swings_both_ways_and_comes_back() {
        let swings: Vec<Sway> = (0..period()).map(|tick| sway(tick, 3, true)).collect();
        let sideways =
            |pick: fn(f32, f32) -> f32| swings.iter().map(|swing| swing.canopy.0).fold(0.0, pick);
        assert!((sideways(f32::min) + 2.0).abs() < 0.1);
        assert!((sideways(f32::max) - 2.0).abs() < 0.1);
        for swing in &swings {
            assert!((0.0..=0.5).contains(&swing.canopy.1));
            assert!((swing.canopy.1 - 0.5 * (swing.canopy.0 / 2.0).powi(2)).abs() < 1e-5);
        }
        assert!(swings.iter().any(|swing| swing.canopy.1 > 0.45));
        assert!(swings.iter().any(|swing| swing.canopy.1 < 0.05));
        for tick in [0, 17, 80] {
            let first = sway(tick, 3, true).canopy;
            let again = sway(tick + period(), 3, true).canopy;
            assert!((first.0 - again.0).abs() < 1e-5);
            assert!((first.1 - again.1).abs() < 1e-5);
        }
    }

    #[test]
    fn the_load_swings_against_the_canopy() {
        for tick in 0..period() {
            let swing = sway(tick, 0, true);
            assert_eq!(swing.load, (-swing.canopy.0 / 2.0, 0.0));
        }
    }

    #[test]
    fn two_units_do_not_swing_together() {
        for phase in 0..8 {
            let gap = (0..period())
                .map(|tick| {
                    (sway(tick, phase, true).canopy.0 - sway(tick, phase + 1, true).canopy.0).abs()
                })
                .fold(0.0, f32::max);
            assert!(gap > 1.0);
        }
    }

    #[test]
    fn still_without_animations() {
        for tick in 0..period() {
            let swing = sway(tick, 5, false);
            assert_eq!(swing.canopy, (0.0, 0.0));
            assert_eq!(swing.load, (0.0, 0.0));
        }
    }

    #[test]
    fn the_canopy_shows_for_every_dropped_unit() {
        assert!(canopy_visible(Motion::Parachute, true, 44, 40));
        assert!(!canopy_visible(Motion::Parachute, true, 43, 40));
        assert!(!canopy_visible(Motion::Parachute, false, 44, 40));
        for motion in [Motion::Airborne, Motion::Grounded, Motion::Aboard] {
            assert!(!canopy_visible(motion, true, 44, 40));
        }
    }
}
