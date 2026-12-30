use crate::tutorial_levels::{Pupil, fits_the_frame};
use sf_core::IVec2;
use sf_game::tutorial::{Defeat, Outcome};
use sf_game::{Buttons, Command, Phase, WeaponCategory, WeaponKind};

fn call(pupil: &mut Pupil, x: i32, y: i32) {
    pupil.order(Command::SetTarget(IVec2 { x, y }));
    pupil.fire();
}

fn call_twice(pupil: &mut Pupil, first: i32, second: i32, y: i32) {
    call(pupil, first, y);
    pupil.next_turn();
    call(pupil, second, y);
}

fn release_and_blow_after(pupil: &mut Pupil, ticks: u32) {
    pupil.fire();
    pupil.wait(ticks);
    pupil.fire();
}

fn walk_jumping_to(pupil: &mut Pupil, x: i32) {
    for tick in 0..600 {
        if pupil.x() >= x {
            break;
        }
        let jump = if tick % 45 == 0 {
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
        let jump = if jump_every > 0 && tick % jump_every == 0 {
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
    pupil.hold(Buttons::FIRE | Buttons::DOWN, depth);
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
    let mut pupil = Pupil::medium(WeaponKind::Airstrike);
    call_twice(&mut pupil, 400, 424, 125);
    pupil.wins();
}

#[test]
fn one_strike_allows_for_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::Airstrike);
    call(&mut pupil, 420, 125);
    pupil.wins();
}

#[test]
fn the_easy_strike_drifts_past() {
    let mut pupil = Pupil::hard(WeaponKind::Airstrike);
    call(&mut pupil, 438, 125);
    pupil.is_not_won();
}

#[test]
fn napalm_runs_over_the_slope() {
    let mut pupil = Pupil::medium(WeaponKind::Napalm);
    call_twice(&mut pupil, 360, 408, 105);
    pupil.wins();
}

#[test]
fn napalm_against_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::Napalm);
    call(&mut pupil, 372, 105);
    pupil.wins();
}

#[test]
fn the_easy_napalm_misses_the_slope() {
    let mut pupil = Pupil::hard(WeaponKind::Napalm);
    call(&mut pupil, 380, 128);
    pupil.is_not_won();
}

#[test]
fn two_bombs_open_the_deep_fortress() {
    let mut pupil = Pupil::medium(WeaponKind::AtomicBomb);
    call_twice(&mut pupil, 432, 472, 100);
    pupil.wins();
}

#[test]
fn the_bomb_is_called_before_taking_shelter() {
    let mut pupil = Pupil::hard(WeaponKind::AtomicBomb);
    call(&mut pupil, 440, 100);
    pupil.retreat(Buttons::LEFT);
    pupil.wins();
}

#[test]
fn the_easy_bomb_without_shelter_is_not_enough() {
    let mut pupil = Pupil::hard(WeaponKind::AtomicBomb);
    call(&mut pupil, 442, 100);
    pupil.is_not_won();
}

#[test]
fn the_sheep_hops_over_the_blocks() {
    let mut pupil = Pupil::medium(WeaponKind::Sheep);
    release_and_blow_after(&mut pupil, 500);
    pupil.wins();
}

#[test]
fn the_sheep_blows_up_between_the_two_targets() {
    let mut pupil = Pupil::hard(WeaponKind::Sheep);
    release_and_blow_after(&mut pupil, 490);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Clone);
    pupil.hold(Buttons::FIRE, 60);
    pupil.wait(1);
    pupil.wins();
}

#[test]
fn the_clone_takes_the_lower_way() {
    let mut pupil = Pupil::hard(WeaponKind::Clone);
    pupil.walk_to(286);
    pupil.wait(60);
    pupil.hold(Buttons::RIGHT, 2);
    pupil.wait(5);
    pupil.hold(Buttons::FIRE, 80);
    pupil.wait(1);
    pupil.wins();
}

#[test]
fn the_easy_clone_stays_on_top() {
    let mut pupil = Pupil::hard(WeaponKind::Clone);
    pupil.hold(Buttons::FIRE, 80);
    pupil.wait(1);
    pupil.is_not_won();
}

#[test]
fn the_bubble_crosses_two_mines() {
    let mut pupil = Pupil::medium(WeaponKind::Bubble);
    pupil.walk_to(304);
    bubble_and_run(&mut pupil, 0);
    pupil.wins();
}

#[test]
fn the_bubble_jumps_to_the_ledge() {
    let mut pupil = Pupil::hard(WeaponKind::Bubble);
    pupil.walk_to(308);
    bubble_and_run(&mut pupil, 60);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Fist);
    walk_jumping_to(&mut pupil, 337);
    pupil.fire();
    pupil.wins();
}

#[test]
fn a_punch_on_each_side() {
    let mut pupil = Pupil::hard(WeaponKind::Fist);
    pupil.walk_to(320);
    pupil.wait(20);
    pupil.fire();
    pupil.next_turn();
    pupil.walk_to(344);
    pupil.wait(20);
    pupil.fire();
    pupil.wins();
    assert_eq!(pupil.course.mission().seconds, 60);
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
    let mut pupil = Pupil::medium(WeaponKind::Bat);
    face_and_swing(&mut pupil, 320, 45);
    pupil.wins();
}

#[test]
fn the_bat_drops_into_the_narrow_hole() {
    let mut pupil = Pupil::hard(WeaponKind::Bat);
    face_and_swing(&mut pupil, 320, 75);
    pupil.wins();
}

#[test]
fn the_easy_swing_flies_past_the_hole() {
    let mut pupil = Pupil::hard(WeaponKind::Bat);
    face_and_swing(&mut pupil, 338, 20);
    pupil.is_not_won();
}

#[test]
fn the_gallery_bends_around_the_bedrock() {
    let mut pupil = Pupil::medium(WeaponKind::Drill);
    dig_down_then(&mut pupil, 302, 200, Buttons::RIGHT);
    pupil.wins();
}

#[test]
fn the_gallery_passes_under_the_lava() {
    let mut pupil = Pupil::hard(WeaponKind::Drill);
    dig_down_then(&mut pupil, 314, 160, Buttons::RIGHT);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Grapple);
    pupil.walk_to(322);
    pupil.shoot(50);
    pupil.hold(Buttons::RIGHT, 83);
    release_and_fly(&mut pupil);
    pupil.hold(Buttons::RIGHT, 10);
    pupil.shoot(61);
    pupil.hold(Buttons::RIGHT, 22);
    release_and_fly(&mut pupil);
    pupil.hold(Buttons::RIGHT, 200);
    pupil.wins();
}

#[test]
fn a_long_swing_under_the_high_ceiling() {
    let mut pupil = Pupil::hard(WeaponKind::Grapple);
    pupil.walk_to(320);
    pupil.shoot(60);
    pupil.hold(Buttons::RIGHT, 100);
    release_and_fly(&mut pupil);
    pupil.hold(Buttons::RIGHT, 200);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Teleporter);
    call(&mut pupil, 410, 120);
    pupil.wins();
}

#[test]
fn the_teleporter_visits_two_rooms() {
    let mut pupil = Pupil::hard(WeaponKind::Teleporter);
    call(&mut pupil, 408, 120);
    pupil.next_turn();
    assert_eq!(pupil.course.step(), 1);
    assert_eq!(pupil.course.game().phase(), Phase::Action);
    call(&mut pupil, 341, 156);
    pupil.wins();
}

#[test]
fn the_easy_jump_misses_the_small_room() {
    let mut pupil = Pupil::hard(WeaponKind::Teleporter);
    call(&mut pupil, 405, 124);
    pupil.is_not_won();
}

#[test]
fn the_better_future_clears_the_hill() {
    let mut pupil = Pupil::medium(WeaponKind::TimePill);
    two_futures(&mut pupil, 60, 65);
    pupil.wins();
}

#[test]
fn one_rocket_per_future_against_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::TimePill);
    two_futures(&mut pupil, 45, 56);
    pupil.wins();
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
