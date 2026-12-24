use crate::anim::lerp;
use crate::battle_view::parachute_open;
use sf_game::Motion;
use sf_game::tuning::TICKS_PER_SECOND;
use sf_sim::{MaterialKind, World};
use std::f32::consts::TAU;

pub const SWAY_SECONDS: f32 = 2.4;
const SWAY_REACH: f32 = 3.0;
const SWAY_LIFT: f32 = 0.5;
const PHASE_SPREAD: f32 = 0.381966;
const SWAY_FRAMES: usize = 4;
const OPENING_ROWS: i32 = 10;
const LANDING_ROWS: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub offset: (f32, f32),
    pub frame: usize,
}

fn sway_period() -> u64 {
    (SWAY_SECONDS * TICKS_PER_SECOND as f32).round() as u64
}

pub fn sway_ticks(tick: u64, alpha: f32) -> f32 {
    (tick % sway_period()) as f32 + alpha
}

pub fn sway(ticks: f32, phase: u8, strength: f32, animated: bool) -> Sway {
    if !animated {
        return Sway {
            offset: (0.0, 0.0),
            frame: 0,
        };
    }
    let turns = (ticks / sway_period() as f32 + f32::from(phase) * PHASE_SPREAD).rem_euclid(1.0);
    let swing = (turns * TAU).sin();
    Sway {
        offset: (
            SWAY_REACH * strength * swing,
            -SWAY_LIFT * strength * swing * swing,
        ),
        frame: (turns * SWAY_FRAMES as f32).round() as usize % SWAY_FRAMES,
    }
}

pub fn load_frame(frame: usize, mirrored: bool) -> usize {
    if mirrored {
        (SWAY_FRAMES - frame % SWAY_FRAMES) % SWAY_FRAMES
    } else {
        frame
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sway_strength(opened_rows: i32, clearance: i32) -> f32 {
    smoothstep(opened_rows as f32 / OPENING_ROWS as f32)
        * smoothstep(clearance as f32 / LANDING_ROWS as f32)
}

pub fn drawn_strength(opened_rows: i32, clearance: i32, drop: f32) -> f32 {
    let whole = drop.floor();
    let rows = whole as i32;
    let here = sway_strength(opened_rows + rows, clearance - rows);
    let below = sway_strength(opened_rows + rows + 1, clearance - rows - 1);
    lerp(here, below, drop - whole)
}

pub fn clearance(world: &World, column: i32, from_row: i32) -> i32 {
    (0..LANDING_ROWS)
        .take_while(|&depth| {
            matches!(
                world.material(column, from_row + depth).kind(),
                MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
            )
        })
        .count() as i32
}

pub fn canopy_visible(motion: Motion, alive: bool, top_y: i32, bay_row: i32) -> bool {
    alive && motion == Motion::Parachute && parachute_open(top_y, bay_row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::{Material, World};

    fn period() -> u64 {
        (SWAY_SECONDS * TICKS_PER_SECOND as f32).round() as u64
    }

    fn cycle(phase: u8, strength: f32) -> Vec<Sway> {
        (0..period())
            .map(|tick| sway(sway_ticks(tick, 0.0), phase, strength, true))
            .collect()
    }

    #[test]
    fn the_offset_swings_both_ways_and_comes_back() {
        let swings = cycle(3, 1.0);
        let sideways =
            |pick: fn(f32, f32) -> f32| swings.iter().map(|swing| swing.offset.0).fold(0.0, pick);
        assert!((sideways(f32::min) + 3.0).abs() < 0.1);
        assert!((sideways(f32::max) - 3.0).abs() < 0.1);
        for swing in &swings {
            assert!((-0.5..=0.0).contains(&swing.offset.1));
            assert!((swing.offset.1 + 0.5 * (swing.offset.0 / 3.0).powi(2)).abs() < 1e-5);
        }
        for tick in [0, 17, 80] {
            let first = sway(sway_ticks(tick, 0.25), 3, 1.0, true);
            let again = sway(sway_ticks(tick + period(), 0.25), 3, 1.0, true);
            assert!((first.offset.0 - again.offset.0).abs() < 1e-4);
            assert!((first.offset.1 - again.offset.1).abs() < 1e-4);
        }
    }

    #[test]
    fn the_offset_is_continuous_between_ticks() {
        for tick in 0..period() * 2 {
            let now = sway(sway_ticks(tick, 0.0), 1, 1.0, true).offset;
            let next = sway(sway_ticks(tick + 1, 0.0), 1, 1.0, true).offset;
            assert!((now.0 - next.0).hypot(now.1 - next.1) < 0.4, "{tick}");
        }
    }

    #[test]
    fn late_ticks_keep_their_precision() {
        let late = period() * 10_000_000 + 17;
        assert_eq!(sway_ticks(late, 0.5), 17.5);
    }

    #[test]
    fn the_frame_follows_the_swing() {
        let quarter = period() as f32 / 4.0;
        for (quarters, frame) in [
            (0.0, 0),
            (1.0, 1),
            (2.0, 2),
            (3.0, 3),
            (0.4, 0),
            (0.6, 1),
            (3.6, 0),
        ] {
            let swing = sway(quarters * quarter, 0, 1.0, true);
            assert_eq!(swing.frame, frame, "{quarters}");
        }
        assert!(sway(quarter, 0, 1.0, true).offset.0 > 2.9);
        assert!(sway(3.0 * quarter, 0, 1.0, true).offset.0 < -2.9);
    }

    #[test]
    fn a_mirrored_load_still_trails_with_the_canopy() {
        for (frame, mirrored) in [(0, 0), (1, 3), (2, 2), (3, 1)] {
            assert_eq!(load_frame(frame, false), frame);
            assert_eq!(load_frame(frame, true), mirrored);
        }
    }

    #[test]
    fn two_units_do_not_swing_together() {
        for phase in 0..8 {
            let gap = cycle(phase, 1.0)
                .iter()
                .zip(cycle(phase + 1, 1.0))
                .map(|(one, other)| (one.offset.0 - other.offset.0).abs())
                .fold(0.0, f32::max);
            assert!(gap > 1.0);
        }
    }

    #[test]
    fn still_without_animations_or_strength() {
        for tick in 0..period() {
            let swing = sway(sway_ticks(tick, 0.0), 5, 1.0, false);
            assert_eq!(swing.offset, (0.0, 0.0));
            assert_eq!(swing.frame, 0);
        }
        for swing in cycle(5, 0.0) {
            assert_eq!(swing.offset, (0.0, 0.0));
        }
    }

    #[test]
    fn the_strength_fades_at_the_opening_and_before_the_ground() {
        assert_eq!(sway_strength(0, 30), 0.0);
        assert_eq!(sway_strength(30, 0), 0.0);
        assert_eq!(sway_strength(-3, 30), 0.0);
        assert_eq!(sway_strength(10, 12), 1.0);
        assert_eq!(sway_strength(50, 40), 1.0);
        assert!((sway_strength(5, 12) - 0.5).abs() < 1e-6);
        assert!((sway_strength(10, 3) - 0.15625).abs() < 1e-6);
    }

    #[test]
    fn the_strength_glides_between_rows() {
        assert_eq!(drawn_strength(5, 12, 0.0), sway_strength(5, 12));
        assert!((drawn_strength(5, 6, 1.0) - sway_strength(6, 5)).abs() < 1e-6);
        assert!((drawn_strength(5, 6, -1.0) - sway_strength(4, 7)).abs() < 1e-6);
        let halfway = (sway_strength(5, 6) + sway_strength(6, 5)) / 2.0;
        assert!((drawn_strength(5, 6, 0.5) - halfway).abs() < 1e-6);
    }

    #[test]
    fn the_clearance_stops_at_solids_and_liquids() {
        let mut world = World::new(16, 64, 1);
        assert_eq!(clearance(&world, 4, 10), 12);
        for material in [
            Material::Rock,
            Material::Sand,
            Material::Water,
            Material::Lava,
        ] {
            world.place(4, 15, material);
            assert_eq!(clearance(&world, 4, 10), 5, "{material:?}");
            assert_eq!(clearance(&world, 4, 15), 0, "{material:?}");
        }
        assert_eq!(clearance(&world, 4, 61), 3);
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
