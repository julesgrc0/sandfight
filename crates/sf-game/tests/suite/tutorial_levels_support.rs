use crate::pupil::{Pupil, steady};
use crate::tutorial_levels::fits_the_frame;
use sf_game::tutorial::{Defeat, Level, Outcome};
use sf_game::{Buttons, Phase, WeaponCategory, WeaponKind};

fn call_twice(pupil: &mut Pupil, first: i32, second: i32, y: i32) {
    pupil.point(first, y);
    pupil.next_turn();
    pupil.point(second, y);
}

fn release_and_blow_after(pupil: &mut Pupil, ticks: u32) {
    pupil.fire();
    pupil.wait(pupil.timed(ticks));
    pupil.fire();
}

pub(crate) fn walk_jumping_to(pupil: &mut Pupil, x: i32) {
    let x = pupil.spot(x);
    for tick in 0..600 {
        if pupil.x() >= x {
            break;
        }
        let jump = if tick % 60 == 0 {
            Buttons::JUMP
        } else {
            Buttons::empty()
        };
        pupil.hold(Buttons::RIGHT | jump, 1);
    }
    pupil.wait(60);
}

fn bubble_and_run(pupil: &mut Pupil, jump_every: u32) {
    pupil.fire();
    for tick in 0..900 {
        if pupil.course.outcome().is_some() {
            break;
        }
        let jump = if jump_every > 0 && tick % jump_every == pupil.timed(jump_every) % jump_every {
            Buttons::JUMP
        } else {
            Buttons::empty()
        };
        pupil.hold(Buttons::RIGHT | jump, 1);
    }
}

fn face_and_swing(pupil: &mut Pupil, x: i32, degrees: i32) {
    pupil.walk_to(x);
    pupil.hold(Buttons::RIGHT, 1);
    pupil.wait(30);
    pupil.shoot(degrees);
}

fn dig_down_then(pupil: &mut Pupil, x: i32, depth: u32, side: Buttons) {
    pupil.walk_to(x);
    pupil.fire();
    pupil.hold(Buttons::FIRE | Buttons::DOWN, pupil.timed(depth));
    pupil.until(Buttons::FIRE | side, |course| course.outcome().is_some());
}

fn release_and_fly(pupil: &mut Pupil) {
    pupil.hold(Buttons::JUMP | Buttons::RIGHT, 1);
}

fn two_futures(pupil: &mut Pupil, degrees: i32, power: u32) {
    pupil.fire();
    for step in [1, 2] {
        pupil.until(Buttons::empty(), |course| course.step() >= step);
        pupil.wait(10);
        pupil.throw(degrees, power);
    }
    pupil.until(Buttons::empty(), |course| course.step() >= 3);
    pupil.wait(30);
    pupil.fire();
}

#[test]
fn every_support_lesson_fits_the_frame() {
    fits_the_frame(WeaponCategory::Support.weapons());
}

#[test]
fn every_tool_lesson_fits_the_frame() {
    fits_the_frame(WeaponCategory::Tools.weapons());
}

#[test]
fn two_strikes_clear_the_bowl() {
    steady(WeaponKind::Airstrike, Level::Medium, |pupil| {
        call_twice(pupil, 390, 422, 125);
    });
}

#[test]
fn one_strike_allows_for_the_wind() {
    steady(WeaponKind::Airstrike, Level::Hard, |pupil| {
        pupil.point(419, 125);
    });
}

#[test]
fn the_easy_strike_drifts_past() {
    let mut pupil = Pupil::hard(WeaponKind::Airstrike);
    pupil.point(438, 125);
    pupil.is_not_won();
}

#[test]
fn napalm_runs_over_the_slope() {
    steady(WeaponKind::Napalm, Level::Medium, |pupil| {
        call_twice(pupil, 360, 396, 105);
    });
}

#[test]
fn napalm_against_the_wind() {
    steady(WeaponKind::Napalm, Level::Hard, |pupil| {
        pupil.point(369, 105);
    });
}

#[test]
fn the_easy_napalm_misses_the_slope() {
    let mut pupil = Pupil::hard(WeaponKind::Napalm);
    pupil.point(380, 128);
    pupil.is_not_won();
}

#[test]
fn two_bombs_open_the_deep_fortress() {
    steady(WeaponKind::AtomicBomb, Level::Medium, |pupil| {
        call_twice(pupil, 420, 422, 100);
    });
}

#[test]
fn the_bomb_is_called_before_taking_shelter() {
    steady(WeaponKind::AtomicBomb, Level::Hard, |pupil| {
        pupil.point(442, 100);
        pupil.retreat(Buttons::LEFT);
    });
}

#[test]
fn the_easy_bomb_without_shelter_is_not_enough() {
    let mut pupil = Pupil::hard(WeaponKind::AtomicBomb);
    pupil.point(442, 100);
    pupil.is_not_won();
}

#[test]
fn the_sheep_hops_over_the_blocks() {
    steady(WeaponKind::Sheep, Level::Medium, |pupil| {
        release_and_blow_after(pupil, 500);
    });
}

#[test]
fn the_sheep_blows_up_between_the_two_targets() {
    steady(WeaponKind::Sheep, Level::Hard, |pupil| {
        release_and_blow_after(pupil, 490);
    });
}

#[test]
fn the_easy_timing_is_too_early() {
    let mut pupil = Pupil::hard(WeaponKind::Sheep);
    pupil.fire();
    pupil.until(Buttons::empty(), |course| {
        course
            .game()
            .walkers()
            .iter()
            .any(|sheep| sheep.body.center().x >= 381)
    });
    pupil.fire();
    pupil.is_not_won();
}

#[test]
fn a_measured_clone_stops_at_the_target() {
    steady(WeaponKind::Clone, Level::Medium, |pupil| {
        pupil.hold(Buttons::FIRE, pupil.timed(60));
        pupil.wait(1);
    });
}

#[test]
fn the_clone_takes_the_lower_way() {
    steady(WeaponKind::Clone, Level::Hard, |pupil| {
        pupil.walk_to(288);
        pupil.wait(60);
        pupil.hold(Buttons::RIGHT, 2);
        pupil.wait(5);
        pupil.hold(Buttons::FIRE, pupil.timed(80));
        pupil.wait(1);
    });
}

#[test]
fn the_easy_clone_stays_on_top() {
    let mut pupil = Pupil::hard(WeaponKind::Clone);
    pupil.hold(Buttons::FIRE, pupil.timed(80));
    pupil.wait(1);
    pupil.is_not_won();
}

#[test]
fn the_bubble_crosses_two_mines() {
    steady(WeaponKind::Bubble, Level::Medium, |pupil| {
        pupil.walk_to(304);
        bubble_and_run(pupil, 0);
    });
}

#[test]
fn the_bubble_jumps_to_the_ledge() {
    steady(WeaponKind::Bubble, Level::Hard, |pupil| {
        pupil.walk_to(302);
        bubble_and_run(pupil, 60);
    });
}

#[test]
fn the_easy_walk_does_not_reach_the_ledge() {
    let mut pupil = Pupil::hard(WeaponKind::Bubble);
    bubble_and_run(&mut pupil, 0);
    pupil.is_not_won();
}

#[test]
fn the_raised_bubble_keeps_the_lesson_open() {
    let mut pupil = Pupil::hard(WeaponKind::Bubble);
    pupil.fire();
    pupil.wait(90);
    assert_eq!(pupil.course.ammo_left(), Some(0));
    assert_eq!(pupil.course.outcome(), None);
}

#[test]
fn a_bubble_left_unused_ends_the_lesson() {
    let mut pupil = Pupil::hard(WeaponKind::Bubble);
    pupil.fire();
    pupil.next_turn();
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn a_punch_from_the_ledge() {
    steady(WeaponKind::Fist, Level::Medium, |pupil| {
        walk_jumping_to(pupil, 338);
        pupil.fire();
    });
}

#[test]
fn a_punch_on_each_side() {
    steady(WeaponKind::Fist, Level::Hard, |pupil| {
        pupil.walk_to(320);
        pupil.wait(20);
        pupil.fire();
        pupil.next_turn();
        pupil.walk_to(344);
        pupil.wait(20);
        pupil.fire();
        pupil.wins();
        assert_eq!(pupil.course.mission().seconds, 60);
    });
}

#[test]
fn the_easy_punch_leaves_one_standing() {
    let mut pupil = Pupil::hard(WeaponKind::Fist);
    pupil.walk_to(338);
    pupil.fire();
    pupil.is_not_won();
}

#[test]
fn the_bat_lofts_over_the_wall() {
    steady(WeaponKind::Bat, Level::Medium, |pupil| {
        face_and_swing(pupil, 319, 55);
    });
}

#[test]
fn the_bat_drops_into_the_narrow_hole() {
    steady(WeaponKind::Bat, Level::Hard, |pupil| {
        face_and_swing(pupil, 320, 75);
    });
}

#[test]
fn the_easy_swing_flies_past_the_hole() {
    let mut pupil = Pupil::hard(WeaponKind::Bat);
    face_and_swing(&mut pupil, 338, 20);
    pupil.is_not_won();
}

#[test]
fn the_gallery_bends_around_the_bedrock() {
    steady(WeaponKind::Drill, Level::Medium, |pupil| {
        dig_down_then(pupil, 302, 200, Buttons::RIGHT);
    });
}

#[test]
fn the_gallery_passes_under_the_lava() {
    steady(WeaponKind::Drill, Level::Hard, |pupil| {
        dig_down_then(pupil, 306, 170, Buttons::RIGHT);
    });
}

#[test]
fn the_easy_shaft_does_not_reach_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::Drill);
    pupil.walk_to(340);
    pupil.fire();
    pupil.hold(Buttons::FIRE | Buttons::DOWN, 600);
    pupil.is_not_won();
}

#[test]
fn two_ropes_cross_the_wide_gap() {
    steady(WeaponKind::Grapple, Level::Medium, |pupil| {
        pupil.walk_to(322);
        pupil.shoot(50);
        pupil.hold(Buttons::RIGHT, pupil.timed(83));
        release_and_fly(pupil);
        pupil.hold(Buttons::RIGHT, 10);
        pupil.shoot(61);
        pupil.hold(Buttons::RIGHT, pupil.timed(22));
        release_and_fly(pupil);
        pupil.hold(Buttons::RIGHT, 200);
    });
}

#[test]
fn a_long_swing_under_the_high_ceiling() {
    steady(WeaponKind::Grapple, Level::Hard, |pupil| {
        pupil.walk_to(320);
        pupil.shoot(60);
        pupil.hold(Buttons::RIGHT, pupil.timed(100));
        release_and_fly(pupil);
        pupil.hold(Buttons::RIGHT, 200);
    });
}

#[test]
fn the_easy_swing_falls_short_of_the_high_ceiling() {
    let mut pupil = Pupil::hard(WeaponKind::Grapple);
    pupil.walk_to(322);
    pupil.shoot(50);
    pupil.hold(Buttons::RIGHT, 44);
    release_and_fly(&mut pupil);
    pupil.hold(Buttons::RIGHT, 40);
    pupil.is_not_won();
}

#[test]
fn the_teleporter_fits_a_small_room() {
    steady(WeaponKind::Teleporter, Level::Medium, |pupil| {
        pupil.point(410, 120);
    });
}

#[test]
fn the_teleporter_visits_two_rooms() {
    steady(WeaponKind::Teleporter, Level::Hard, |pupil| {
        pupil.point(408, 120);
        pupil.next_turn();
        assert_eq!(pupil.course.step(), 1);
        assert_eq!(pupil.course.game().phase(), Phase::Action);
        pupil.point(342, 154);
    });
}

#[test]
fn the_easy_jump_misses_the_small_room() {
    let mut pupil = Pupil::hard(WeaponKind::Teleporter);
    pupil.point(405, 124);
    pupil.is_not_won();
}

#[test]
fn the_better_future_clears_the_hill() {
    steady(WeaponKind::TimePill, Level::Medium, |pupil| {
        two_futures(pupil, 60, 65);
    });
}

#[test]
fn one_rocket_per_future_against_the_wind() {
    steady(WeaponKind::TimePill, Level::Hard, |pupil| {
        two_futures(pupil, 45, 56);
    });
}

#[test]
fn the_easy_futures_miss_in_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::TimePill);
    pupil.fire();
    pupil.until(Buttons::empty(), |course| course.step() >= 1);
    pupil.throw(45, 40);
    pupil.until(Buttons::empty(), |course| course.step() >= 2);
    pupil.throw(45, 55);
    pupil.until(Buttons::empty(), |course| course.step() >= 3);
    pupil.wait(30);
    pupil.fire();
    pupil.is_not_won();
}
