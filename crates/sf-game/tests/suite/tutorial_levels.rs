use crate::pupil::{Pupil, RETREAT_TICKS, steady};
use crate::tutorial_levels_support::walk_jumping_to;
use sf_game::tutorial::{Course, Defeat, Level, Outcome, Subject};
use sf_game::{Buttons, Command, Facing, Phase, WeaponCategory, WeaponKind};

pub(crate) fn fits_the_frame(weapons: &[WeaponKind]) {
    for &weapon in weapons {
        for level in [Level::Medium, Level::Hard] {
            let course = Course::new(Subject::Weapon(weapon), level);
            let stage = course.stage();
            let whole = |area| stage.union(&area) == stage;
            assert!(
                course.game().units().iter().all(|unit| whole(unit.rect())),
                "{weapon:?} {level:?}"
            );
            assert!(
                stage.width() <= 216 && stage.height() <= 170,
                "{weapon:?} {level:?}"
            );
        }
    }
}

#[test]
fn every_shot_lesson_fits_the_frame() {
    fits_the_frame(WeaponCategory::Shots.weapons());
}

#[test]
fn every_explosive_lesson_fits_the_frame() {
    fits_the_frame(WeaponCategory::Explosives.weapons());
}

#[test]
fn every_material_lesson_fits_the_frame() {
    fits_the_frame(WeaponCategory::Materials.weapons());
}

#[test]
fn a_rocket_arcs_over_the_hill() {
    steady(WeaponKind::Rocket, Level::Medium, |pupil| {
        pupil.throw(45, 68);
    });
}

#[test]
fn two_rockets_fight_the_wind() {
    steady(WeaponKind::Rocket, Level::Hard, |pupil| {
        pupil.throw(10, 90);
        pupil.next_turn();
        pupil.throw(15, 90);
    });
}

#[test]
fn the_easy_rockets_miss_in_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::Rocket);
    pupil.throw(45, 41);
    pupil.next_turn();
    pupil.throw(45, 76);
    pupil.is_not_won();
}

#[test]
fn the_rifle_climbs_the_pillars() {
    steady(WeaponKind::Rifle, Level::Medium, |pupil| {
        pupil.shoot(15);
        pupil.shoot(45);
    });
}

#[test]
fn the_rifle_threads_the_loophole() {
    steady(WeaponKind::Rifle, Level::Hard, |pupil| {
        pupil.shoot(0);
        pupil.shoot(30);
        pupil.next_turn();
        pupil.shoot(10);
    });
}

#[test]
fn the_easy_rifle_shots_are_not_enough() {
    let mut pupil = Pupil::hard(WeaponKind::Rifle);
    pupil.shoot(16);
    pupil.shoot(19);
    pupil.is_not_won();
}

#[test]
fn the_machine_gun_reaches_past_the_cover() {
    steady(WeaponKind::MachineGun, Level::Medium, |pupil| {
        pupil.aim(0);
        pupil.hold(Buttons::FIRE, pupil.timed(165));
        pupil.next_turn();
        pupil.until(Buttons::FIRE, |course| course.outcome().is_some());
    });
}

#[test]
fn one_burst_sweeps_from_the_ground_to_the_ledge() {
    steady(WeaponKind::MachineGun, Level::Hard, |pupil| {
        pupil.aim(0);
        pupil.hold(Buttons::FIRE, pupil.timed(60));
        let top = 35 + pupil.slip.degrees;
        pupil.until(Buttons::FIRE | Buttons::UP, |course| {
            course.pupil().aim_degrees >= top
        });
        pupil.until(Buttons::FIRE, |course| course.outcome().is_some());
    });
}

#[test]
fn a_burst_held_at_one_angle_cannot_take_both_targets() {
    for degrees in [0, 38] {
        let mut pupil = Pupil::hard(WeaponKind::MachineGun);
        pupil.aim(degrees);
        pupil.until(Buttons::FIRE, |course| course.outcome().is_some());
        assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
    }
}

#[test]
fn the_missile_weaves_between_two_walls() {
    steady(WeaponKind::HomingMissile, Level::Medium, |pupil| {
        pupil.mark_first_target();
        pupil.throw(70, 90);
    });
}

#[test]
fn the_missile_dives_into_the_cave() {
    steady(WeaponKind::HomingMissile, Level::Hard, |pupil| {
        pupil.mark_first_target();
        pupil.throw(85, 60);
    });
}

#[test]
fn the_easy_missile_stays_outside_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::HomingMissile);
    pupil.mark_first_target();
    pupil.throw(75, 80);
    pupil.is_not_won();
}

#[test]
fn one_ray_crosses_three_rooms() {
    steady(WeaponKind::XRay, Level::Medium, |pupil| {
        pupil.shoot(-20);
    });
}

#[test]
fn the_ray_lines_up_from_further_on() {
    steady(WeaponKind::XRay, Level::Hard, |pupil| {
        pupil.walk_to(338);
        pupil.shoot(-40);
    });
}

#[test]
fn the_easy_ray_misses_from_the_start() {
    let mut pupil = Pupil::hard(WeaponKind::XRay);
    pupil.shoot(-22);
    pupil.is_not_won();
}

#[test]
fn a_timed_grenade_fits_the_narrow_hole() {
    steady(WeaponKind::Grenade, Level::Medium, |pupil| {
        pupil.fused(3, 35, 45);
    });
}

#[test]
fn a_grenade_bounces_back_under_the_roof() {
    steady(WeaponKind::Grenade, Level::Hard, |pupil| {
        pupil.fused(3, 65, 68);
    });
}

#[test]
fn the_grenade_comes_back_off_the_far_wall() {
    let mut pupil = Pupil::hard(WeaponKind::Grenade);
    pupil.fused(3, 65, 68);
    let mut furthest = 0;
    for _ in 0..900 {
        let grenade = pupil.course.game().projectiles().first();
        furthest = furthest.max(grenade.map_or(0, |one| one.pos.x.floor()));
        pupil.wait(1);
    }
    assert!(furthest >= 384, "{furthest}");
    pupil.wins();
}

#[test]
fn the_easy_grenade_does_not_get_under() {
    let mut pupil = Pupil::hard(WeaponKind::Grenade);
    pupil.fused(3, 50, 45);
    pupil.is_not_won();
}

#[test]
fn frags_reach_both_floors() {
    steady(WeaponKind::FragGrenade, Level::Medium, |pupil| {
        pupil.fused(3, -5, 60);
    });
}

#[test]
fn frags_slip_under_the_roof() {
    steady(WeaponKind::FragGrenade, Level::Hard, |pupil| {
        pupil.fused(1, 10, 60);
    });
}

#[test]
fn the_easy_frag_grenade_does_not_get_under() {
    let mut pupil = Pupil::hard(WeaponKind::FragGrenade);
    pupil.fused(1, 15, 60);
    pupil.is_not_won();
}

#[test]
fn a_blessing_behind_the_wall_leaves_the_pupil_safe() {
    steady(WeaponKind::BlessedGrenade, Level::Medium, |pupil| {
        pupil.fused(1, 65, 68);
    });
}

#[test]
fn a_blessing_fills_the_cave() {
    steady(WeaponKind::BlessedGrenade, Level::Hard, |pupil| {
        pupil.fused(3, 5, 90);
    });
}

#[test]
fn the_easy_blessing_is_not_enough_for_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::BlessedGrenade);
    pupil.throw(45, 51);
    pupil.is_not_won();
}

#[test]
fn bananas_climb_the_stairs() {
    steady(WeaponKind::Banana, Level::Medium, |pupil| {
        pupil.fused(3, 30, 60);
    });
}

#[test]
fn bananas_rain_on_both_sides_of_the_wall() {
    steady(WeaponKind::Banana, Level::Hard, |pupil| {
        pupil.fused(2, 10, 60);
    });
}

#[test]
fn the_easy_banana_stops_short_of_the_far_side() {
    let mut pupil = Pupil::hard(WeaponKind::Banana);
    pupil.throw(45, 45);
    pupil.is_not_won();
}

#[test]
fn dynamite_in_the_pit_is_fled_with_jumps() {
    steady(WeaponKind::Dynamite, Level::Medium, |pupil| {
        pupil.walk_to(337);
        pupil.fire();
        pupil.leap_away();
    });
}

#[test]
fn walking_does_not_leave_the_pit() {
    let mut pupil = Pupil::medium(WeaponKind::Dynamite);
    pupil.walk_to(336);
    pupil.fire();
    pupil.retreat(Buttons::LEFT);
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Hurt)));
}

#[test]
fn dynamite_at_the_end_of_the_corridor() {
    steady(WeaponKind::Dynamite, Level::Hard, |pupil| {
        pupil.walk_to(338);
        pupil.fire();
        pupil.retreat(Buttons::LEFT);
    });
}

#[test]
fn the_easy_spot_leaves_the_corridor_target_standing() {
    let mut pupil = Pupil::hard(WeaponKind::Dynamite);
    pupil.walk_to(328);
    pupil.fire();
    pupil.retreat(Buttons::LEFT);
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn two_mines_wait_for_two_walkers() {
    steady(WeaponKind::Mine, Level::Medium, |pupil| {
        pupil.walk_to(360);
        pupil.fire();
        pupil.reach(1);
        pupil.hold(Buttons::LEFT, pupil.timed(170));
        pupil.next_turn();
        pupil.walk_to(384);
        pupil.fire();
        pupil.hold(Buttons::LEFT, pupil.timed(170));
    });
}

#[test]
fn a_single_mine_catches_the_fast_walker() {
    steady(WeaponKind::Mine, Level::Hard, |pupil| {
        pupil.walk_to(372);
        pupil.fire();
        pupil.reach(1);
        pupil.hold(Buttons::LEFT, pupil.timed(170));
    });
}

#[test]
fn a_misplaced_single_mine_ends_the_lesson() {
    let mut pupil = Pupil::hard(WeaponKind::Mine);
    pupil.walk_to(330);
    pupil.fire();
    pupil.hold(Buttons::LEFT, pupil.timed(170));
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Stuck)));
}

#[test]
fn sand_buries_the_target_on_the_platform() {
    steady(WeaponKind::SandBomb, Level::Medium, |pupil| {
        pupil.throw(60, 60);
    });
}

#[test]
fn two_sand_bombs_fill_the_pit() {
    steady(WeaponKind::SandBomb, Level::Hard, |pupil| {
        pupil.throw(10, 60);
        pupil.next_turn();
        pupil.throw(-10, 90);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn the_easy_sand_throw_does_not_fill_the_pit() {
    let mut pupil = Pupil::hard(WeaponKind::SandBomb);
    pupil.throw(45, 51);
    pupil.is_not_won();
    assert_eq!(pupil.course.step(), 0);
}

#[test]
fn water_crusts_the_wider_lava() {
    steady(WeaponKind::WaterBomb, Level::Medium, |pupil| {
        pupil.throw(30, 45);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn one_well_placed_splash_cools_both_basins() {
    steady(WeaponKind::WaterBomb, Level::Hard, |pupil| {
        pupil.throw(35, 60);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn the_easy_water_throw_cools_a_single_basin() {
    let mut pupil = Pupil::hard(WeaponKind::WaterBomb);
    pupil.throw(45, 49);
    pupil.is_not_won();
    assert_eq!(pupil.course.step(), 1);
}

#[test]
fn lava_drops_over_the_wall_onto_the_hut() {
    steady(WeaponKind::LavaCocktail, Level::Medium, |pupil| {
        pupil.throw(56, 67);
    });
}

#[test]
fn two_cocktails_burn_two_huts_in_the_wind() {
    steady(WeaponKind::LavaCocktail, Level::Hard, |pupil| {
        pupil.throw(25, 60);
        pupil.next_turn();
        pupil.throw(10, 90);
    });
}

#[test]
fn the_easy_cocktail_is_not_enough_for_two_huts() {
    let mut pupil = Pupil::hard(WeaponKind::LavaCocktail);
    pupil.throw(50, 65);
    pupil.is_not_won();
}

#[test]
fn acid_eats_the_thick_bridge() {
    steady(WeaponKind::AcidFlask, Level::Medium, |pupil| {
        pupil.throw(15, 90);
    });
}

#[test]
fn acid_melts_through_the_ceiling() {
    steady(WeaponKind::AcidFlask, Level::Hard, |pupil| {
        pupil.throw(45, 60);
    });
}

#[test]
fn the_easy_flask_misses_the_room() {
    let mut pupil = Pupil::hard(WeaponKind::AcidFlask);
    pupil.throw(45, 56);
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn two_walls_span_the_wide_gap() {
    steady(WeaponKind::RockWall, Level::Medium, |pupil| {
        pupil.walk_to(314);
        pupil.shoot(0);
        pupil.next_turn();
        pupil.shoot(30);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn a_wall_makes_a_stair_up_the_cliff() {
    steady(WeaponKind::RockWall, Level::Hard, |pupil| {
        pupil.walk_to(308);
        pupil.shoot(50);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn the_easy_wall_does_not_reach_the_top() {
    let mut pupil = Pupil::hard(WeaponKind::RockWall);
    pupil.walk_to(316);
    pupil.fire();
    pupil.next_turn();
    pupil.hop_right();
    assert_ne!(pupil.course.outcome(), Some(Outcome::Won));
}

#[test]
fn a_leaning_girder_climbs_to_the_far_bank() {
    steady(WeaponKind::Girder, Level::Medium, |pupil| {
        pupil.point(331, 125);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn two_girders_chain_over_the_lava() {
    steady(WeaponKind::Girder, Level::Hard, |pupil| {
        pupil.point(330, 132);
        pupil.next_turn();
        pupil.point(355, 132);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn the_easy_girder_falls_short() {
    let mut pupil = Pupil::hard(WeaponKind::Girder);
    pupil.point(335, 132);
    pupil.next_turn();
    assert_eq!(pupil.course.step(), 0);
}

fn lay_stairs(pupil: &mut Pupil, x: i32, y: i32) {
    pupil.point(x, y);
}

fn climb_to(pupil: &mut Pupil, x: i32) {
    pupil.walk_to(x);
    pupil.wait(20);
}

#[test]
fn stairs_reach_the_ledge() {
    steady(WeaponKind::Stairs, Level::Easy, |pupil| {
        lay_stairs(pupil, 299, 129);
        pupil.next_turn();
        walk_jumping_to(pupil, 350);
    });
}

#[test]
fn stairs_cross_over_the_lava() {
    steady(WeaponKind::Stairs, Level::Medium, |pupil| {
        lay_stairs(pupil, 302, 129);
        pupil.next_turn();
        climb_to(pupil, 350);
    });
}

#[test]
fn two_stairs_chain_to_the_high_ledge() {
    steady(WeaponKind::Stairs, Level::Hard, |pupil| {
        lay_stairs(pupil, 287, 129);
        pupil.next_turn();
        lay_stairs(pupil, 326, 105);
        pupil.next_turn();
        climb_to(pupil, 374);
    });
}

#[test]
fn a_single_stair_stops_short_of_the_high_ledge() {
    let mut pupil = Pupil::at(WeaponKind::Stairs, Level::Hard);
    lay_stairs(&mut pupil, 328, 129);
    pupil.next_turn();
    pupil.hold(Buttons::RIGHT, 600);
    pupil.is_not_won();
}

#[test]
fn the_fort_carries_the_pupil_past_the_turret() {
    steady(WeaponKind::Fort, Level::Easy, |pupil| {
        pupil.fire();
        pupil.next_turn();
        climb_to(pupil, 312);
    });
}

#[test]
fn the_turret_wins_over_a_pupil_in_the_open() {
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Easy);
    for _ in 0..3 {
        pupil.hold(Buttons::LEFT, 30);
        pupil.hold(Buttons::RIGHT, 30);
    }
    pupil.until(Buttons::empty(), |course| course.pupil().hp < 80);
}

#[test]
fn a_fort_raised_on_the_mound_reaches_the_heights() {
    steady(WeaponKind::Fort, Level::Medium, |pupil| {
        pupil.walk_to(310);
        pupil.wait(20);
        pupil.fire();
        pupil.next_turn();
        climb_to(pupil, 342);
    });
}

#[test]
fn the_hidden_target_falls_from_the_crenels() {
    steady(WeaponKind::Fort, Level::Hard, |pupil| {
        pupil.fire();
        pupil.next_turn();
        pupil.walk_to(290);
        pupil.wait(20);
        pupil.order(Command::SelectWeapon(WeaponKind::Rifle));
        pupil.shoot(-18);
    });
}

#[test]
fn the_easy_walk_does_not_touch_the_hidden_target() {
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Hard);
    pupil.fire();
    pupil.next_turn();
    pupil.hold(Buttons::RIGHT, 600);
    pupil.is_not_won();
}

fn raise_defence(pupil: &mut Pupil, x: i32) {
    lay_stairs(pupil, x, 129);
}

fn sit_out(pupil: &mut Pupil) {
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
}

#[test]
fn the_defence_stops_the_rocket() {
    steady(WeaponKind::Interceptor, Level::Easy, |pupil| {
        raise_defence(pupil, 300);
        sit_out(pupil);
    });
}

#[test]
fn an_undefended_pupil_loses_to_the_rocket() {
    let mut pupil = Pupil::at(WeaponKind::Interceptor, Level::Easy);
    pupil.order(Command::SkipTurn);
    sit_out(&mut pupil);
    pupil.is_not_won();
}

#[test]
fn the_defence_stops_the_whole_airstrike() {
    steady(WeaponKind::Interceptor, Level::Medium, |pupil| {
        raise_defence(pupil, 300);
        sit_out(pupil);
    });
}

#[test]
fn one_defence_is_enough_to_survive_both_attacks() {
    steady(WeaponKind::Interceptor, Level::Hard, |pupil| {
        raise_defence(pupil, 260);
        sit_out(pupil);
    });
}

#[test]
fn the_easy_site_is_taken_on_the_hard_lesson() {
    let mut pupil = Pupil::at(WeaponKind::Interceptor, Level::Hard);
    raise_defence(&mut pupil, 300);
    pupil.order(Command::SkipTurn);
    sit_out(&mut pupil);
    pupil.is_not_won();
}

fn raise_tesla(pupil: &mut Pupil, x: i32) {
    lay_stairs(pupil, x, 129);
}

fn walk_left_jumping_to(pupil: &mut Pupil, x: i32) {
    let x = pupil.spot(x);
    for tick in 0..600 {
        if pupil.x() <= x {
            break;
        }
        let jump = if tick % 45 == 0 {
            Buttons::JUMP
        } else {
            Buttons::empty()
        };
        pupil.hold(Buttons::LEFT | jump, 1);
    }
    pupil.wait(60);
}

fn skip_until_judged(pupil: &mut Pupil) {
    for _ in 0..6 {
        pupil.until(Buttons::empty(), |course| {
            course.outcome().is_some() || course.game().phase() == Phase::Action
        });
        if pupil.course.outcome().is_some() {
            return;
        }
        pupil.wait(RETREAT_TICKS);
        pupil.order(Command::SkipTurn);
        pupil.until(Buttons::empty(), |course| {
            course.outcome().is_some() || course.game().phase() != Phase::Action
        });
    }
}

#[test]
fn the_walker_is_caught_by_the_tesla() {
    steady(WeaponKind::Tesla, Level::Easy, |pupil| {
        raise_tesla(pupil, 330);
        skip_until_judged(pupil);
    });
}

#[test]
fn the_water_carries_the_current_to_the_far_target() {
    steady(WeaponKind::Tesla, Level::Medium, |pupil| {
        raise_tesla(pupil, 292);
        skip_until_judged(pupil);
    });
}

#[test]
fn the_target_is_shocked_while_the_pupil_stays_dry() {
    steady(WeaponKind::Tesla, Level::Hard, |pupil| {
        walk_left_jumping_to(pupil, 240);
        raise_tesla(pupil, 256);
        skip_until_judged(pupil);
    });
}

#[test]
fn the_easy_tesla_shocks_a_wading_pupil() {
    let mut pupil = Pupil::at(WeaponKind::Tesla, Level::Hard);
    raise_tesla(&mut pupil, 330);
    skip_until_judged(&mut pupil);
    pupil.is_not_won();
}

fn raise_fan(pupil: &mut Pupil, x: i32) {
    lay_stairs(pupil, x, 129);
}

#[test]
fn the_wind_carries_the_rocket_past_its_range() {
    steady(WeaponKind::Fan, Level::Easy, |pupil| {
        raise_fan(pupil, 256);
        pupil.next_turn();
        pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
        pupil.throw(30, 60);
        skip_until_judged(pupil);
    });
}

#[test]
fn without_the_wind_the_rocket_falls_short() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Easy);
    pupil.walk_to(278);
    pupil.wait(20);
    pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
    pupil.throw(30, 60);
    pupil.next_turn();
    pupil.is_not_won();
}

#[test]
fn the_wind_carries_the_pupil_over_the_pit() {
    steady(WeaponKind::Fan, Level::Medium, |pupil| {
        raise_fan(pupil, 262);
        pupil.next_turn();
        pupil.walk_to(285);
        pupil.wait(20);
        pupil.hold(Buttons::JUMP | Buttons::RIGHT, 1);
        pupil.hold(Buttons::RIGHT, 200);
    });
}

#[test]
fn the_wind_turns_the_rocket_back() {
    steady(WeaponKind::Fan, Level::Hard, |pupil| {
        if pupil.course.pupil().facing == Facing::Right {
            pupil.hold(Buttons::LEFT, 1);
            pupil.wait(2);
        }
        raise_fan(pupil, 368);
        sit_out(pupil);
    });
}

#[test]
fn the_easy_wind_machine_cannot_be_built_on_the_hard_lesson() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Hard);
    raise_fan(&mut pupil, 256);
    assert!(pupil.course.game().projectiles().is_empty());
    pupil.order(Command::SkipTurn);
    sit_out(&mut pupil);
    pupil.is_not_won();
}
