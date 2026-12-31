use sf_core::IVec2;
use sf_game::tutorial::{Course, Defeat, Level, MAX_STARS, Outcome, PUPIL, Subject};
use sf_game::{Buttons, Command, Facing, Phase, TickInput, WeaponCategory, WeaponKind};

const PATIENCE: u32 = 3000;

pub(crate) struct Pupil {
    pub(crate) course: Course,
}

impl Pupil {
    pub(crate) fn at(weapon: WeaponKind, level: Level) -> Pupil {
        Pupil {
            course: Course::new(Subject::Weapon(weapon), level),
        }
    }

    pub(crate) fn medium(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Medium)
    }

    pub(crate) fn hard(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Hard)
    }

    pub(crate) fn x(&self) -> i32 {
        self.course.pupil().rect().min_x
    }

    pub(crate) fn step(&mut self, buttons: Buttons, commands: Vec<Command>) {
        self.course.tick(TickInput { buttons, commands });
    }

    pub(crate) fn hold(&mut self, buttons: Buttons, ticks: u32) {
        for _ in 0..ticks {
            self.step(buttons, Vec::new());
        }
    }

    pub(crate) fn wait(&mut self, ticks: u32) {
        self.hold(Buttons::empty(), ticks);
    }

    pub(crate) fn order(&mut self, command: Command) {
        self.step(Buttons::empty(), vec![command]);
    }

    pub(crate) fn until(&mut self, buttons: Buttons, done: impl Fn(&Course) -> bool) {
        for _ in 0..PATIENCE {
            if done(&self.course) {
                return;
            }
            self.hold(buttons, 1);
        }
        panic!(
            "{:?} waited too long at step {}, x {}, phase {:?}",
            self.course.mission().subject,
            self.course.step(),
            self.x(),
            self.course.game().phase()
        );
    }

    pub(crate) fn walk_to(&mut self, x: i32) {
        let right = self.x() < x;
        let buttons = if right { Buttons::RIGHT } else { Buttons::LEFT };
        self.until(buttons, |course| {
            let now = course.pupil().rect().min_x;
            if right { now >= x } else { now <= x }
        });
    }

    pub(crate) fn aim(&mut self, degrees: i32) {
        let buttons = if self.course.pupil().aim_degrees < degrees {
            Buttons::UP
        } else {
            Buttons::DOWN
        };
        self.until(buttons, |course| course.pupil().aim_degrees == degrees);
    }

    pub(crate) fn fire(&mut self) {
        self.hold(Buttons::FIRE, 1);
        self.wait(1);
    }

    pub(crate) fn shoot(&mut self, degrees: i32) {
        self.aim(degrees);
        self.fire();
    }

    pub(crate) fn throw(&mut self, degrees: i32, power: u32) {
        self.aim(degrees);
        self.hold(Buttons::FIRE, power);
        self.wait(1);
    }

    pub(crate) fn fused(&mut self, seconds: u8, degrees: i32, power: u32) {
        self.order(Command::SetFuse(seconds));
        self.throw(degrees, power);
    }

    pub(crate) fn mark_first_target(&mut self) {
        let target: IVec2 = self.course.game().units()[1].center();
        self.order(Command::SetTarget(target));
    }

    pub(crate) fn next_turn(&mut self) {
        self.until(Buttons::empty(), |course| {
            course.game().phase() != Phase::Action
        });
        self.until(Buttons::empty(), |course| {
            course.game().phase() == Phase::Action && course.game().active_player() == Some(PUPIL)
        });
    }

    pub(crate) fn retreat(&mut self, buttons: Buttons) {
        self.until(buttons, |course| course.game().phase() != Phase::Retreat);
    }

    pub(crate) fn leap_away(&mut self) {
        for tick in 0..PATIENCE {
            if self.course.game().phase() != Phase::Retreat {
                return;
            }
            let jump = if tick % 20 == 0 {
                Buttons::JUMP
            } else {
                Buttons::empty()
            };
            self.hold(Buttons::LEFT | jump, 1);
        }
    }

    pub(crate) fn reach_the_wait(&mut self) {
        self.until(Buttons::empty(), |course| course.step() >= 1);
    }

    fn point(&mut self, x: i32, y: i32) {
        self.order(Command::SetTarget(IVec2 { x, y }));
        self.fire();
    }

    fn hop_right(&mut self) {
        for tick in 0..PATIENCE {
            if self.course.outcome().is_some() {
                return;
            }
            let jump = if tick % 14 == 0 {
                Buttons::JUMP
            } else {
                Buttons::empty()
            };
            self.hold(Buttons::RIGHT | jump, 1);
        }
    }

    pub(crate) fn wins(&mut self) {
        self.until(Buttons::empty(), |course| course.outcome().is_some());
        assert_eq!(self.course.outcome(), Some(Outcome::Won));
        assert_eq!(self.course.stars(), MAX_STARS);
    }

    pub(crate) fn is_not_won(&mut self) {
        self.wait(900);
        assert_ne!(self.course.outcome(), Some(Outcome::Won));
    }
}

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
    let mut pupil = Pupil::medium(WeaponKind::Rocket);
    pupil.throw(56, 71);
    pupil.wins();
}

#[test]
fn two_rockets_fight_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::Rocket);
    pupil.throw(8, 79);
    pupil.next_turn();
    pupil.throw(20, 82);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Rifle);
    pupil.shoot(16);
    pupil.shoot(28);
    pupil.wins();
}

#[test]
fn the_rifle_threads_the_loophole() {
    let mut pupil = Pupil::hard(WeaponKind::Rifle);
    pupil.shoot(-4);
    pupil.shoot(30);
    pupil.next_turn();
    pupil.shoot(9);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::MachineGun);
    pupil.aim(0);
    pupil.hold(Buttons::FIRE, 165);
    pupil.next_turn();
    pupil.until(Buttons::FIRE, |course| course.outcome().is_some());
    pupil.wins();
}

#[test]
fn one_burst_sweeps_from_the_ground_to_the_ledge() {
    let mut pupil = Pupil::hard(WeaponKind::MachineGun);
    pupil.aim(0);
    pupil.hold(Buttons::FIRE, 56);
    pupil.until(Buttons::FIRE | Buttons::UP, |course| {
        course.pupil().aim_degrees >= 38
    });
    pupil.until(Buttons::FIRE, |course| course.outcome().is_some());
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::HomingMissile);
    pupil.mark_first_target();
    pupil.throw(68, 85);
    pupil.wins();
}

#[test]
fn the_missile_dives_into_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::HomingMissile);
    pupil.mark_first_target();
    pupil.throw(48, 51);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::XRay);
    pupil.shoot(-23);
    pupil.wins();
}

#[test]
fn the_ray_lines_up_from_further_on() {
    let mut pupil = Pupil::hard(WeaponKind::XRay);
    pupil.walk_to(338);
    pupil.shoot(-39);
    pupil.wins();
}

#[test]
fn the_easy_ray_misses_from_the_start() {
    let mut pupil = Pupil::hard(WeaponKind::XRay);
    pupil.shoot(-22);
    pupil.is_not_won();
}

#[test]
fn a_timed_grenade_fits_the_narrow_hole() {
    let mut pupil = Pupil::medium(WeaponKind::Grenade);
    pupil.fused(4, 22, 60);
    pupil.wins();
}

#[test]
fn a_grenade_bounces_back_under_the_roof() {
    let mut pupil = Pupil::hard(WeaponKind::Grenade);
    pupil.fused(3, 50, 72);
    let mut furthest = 0;
    while pupil.course.outcome().is_none() {
        let grenade = pupil.course.game().projectiles().first();
        furthest = furthest.max(grenade.map_or(0, |one| one.pos.x.floor()));
        pupil.wait(1);
    }
    assert!(furthest >= 385, "{furthest}");
    pupil.wins();
}

#[test]
fn the_easy_grenade_stays_on_the_roof() {
    let mut pupil = Pupil::hard(WeaponKind::Grenade);
    pupil.throw(40, 49);
    pupil.is_not_won();
}

#[test]
fn frags_reach_both_floors() {
    let mut pupil = Pupil::medium(WeaponKind::FragGrenade);
    pupil.fused(3, 32, 40);
    pupil.wins();
}

#[test]
fn frags_slip_under_the_roof() {
    let mut pupil = Pupil::hard(WeaponKind::FragGrenade);
    pupil.fused(3, 50, 57);
    pupil.wins();
}

#[test]
fn the_easy_frag_grenade_does_not_get_under() {
    let mut pupil = Pupil::hard(WeaponKind::FragGrenade);
    pupil.throw(26, 50);
    pupil.is_not_won();
}

#[test]
fn a_blessing_behind_the_wall_leaves_the_pupil_safe() {
    let mut pupil = Pupil::medium(WeaponKind::BlessedGrenade);
    pupil.fused(3, 46, 58);
    pupil.wins();
}

#[test]
fn a_blessing_fills_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::BlessedGrenade);
    pupil.fused(3, 22, 46);
    pupil.wins();
}

#[test]
fn the_easy_blessing_is_not_enough_for_the_cave() {
    let mut pupil = Pupil::hard(WeaponKind::BlessedGrenade);
    pupil.throw(45, 51);
    pupil.is_not_won();
}

#[test]
fn bananas_climb_the_stairs() {
    let mut pupil = Pupil::medium(WeaponKind::Banana);
    pupil.fused(3, 38, 59);
    pupil.wins();
}

#[test]
fn bananas_rain_on_both_sides_of_the_wall() {
    let mut pupil = Pupil::hard(WeaponKind::Banana);
    pupil.fused(1, 40, 48);
    pupil.wins();
}

#[test]
fn the_easy_banana_stops_short_of_the_far_side() {
    let mut pupil = Pupil::hard(WeaponKind::Banana);
    pupil.throw(45, 45);
    pupil.is_not_won();
}

#[test]
fn dynamite_in_the_pit_is_fled_with_jumps() {
    let mut pupil = Pupil::medium(WeaponKind::Dynamite);
    pupil.walk_to(336);
    pupil.fire();
    pupil.leap_away();
    pupil.wins();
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
    let mut pupil = Pupil::hard(WeaponKind::Dynamite);
    pupil.walk_to(336);
    pupil.fire();
    pupil.retreat(Buttons::LEFT);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Mine);
    pupil.walk_to(360);
    pupil.fire();
    pupil.reach_the_wait();
    pupil.hold(Buttons::LEFT, 170);
    pupil.next_turn();
    pupil.walk_to(384);
    pupil.fire();
    pupil.hold(Buttons::LEFT, 170);
    pupil.wins();
}

#[test]
fn a_single_mine_catches_the_fast_walker() {
    let mut pupil = Pupil::hard(WeaponKind::Mine);
    pupil.walk_to(378);
    pupil.fire();
    pupil.reach_the_wait();
    pupil.hold(Buttons::LEFT, 170);
    pupil.wins();
}

#[test]
fn a_misplaced_single_mine_ends_the_lesson() {
    let mut pupil = Pupil::hard(WeaponKind::Mine);
    pupil.walk_to(372);
    pupil.fire();
    pupil.hold(Buttons::LEFT, 170);
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn sand_buries_the_target_on_the_platform() {
    let mut pupil = Pupil::medium(WeaponKind::SandBomb);
    pupil.throw(47, 64);
    pupil.wins();
}

#[test]
fn two_sand_bombs_fill_the_pit() {
    let mut pupil = Pupil::hard(WeaponKind::SandBomb);
    pupil.throw(-10, 82);
    pupil.next_turn();
    pupil.throw(17, 52);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::WaterBomb);
    pupil.throw(20, 79);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
}

#[test]
fn one_well_placed_splash_cools_both_basins() {
    let mut pupil = Pupil::hard(WeaponKind::WaterBomb);
    pupil.throw(32, 64);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::LavaCocktail);
    pupil.throw(56, 67);
    pupil.wins();
}

#[test]
fn two_cocktails_burn_two_huts_in_the_wind() {
    let mut pupil = Pupil::hard(WeaponKind::LavaCocktail);
    pupil.throw(26, 58);
    pupil.next_turn();
    pupil.throw(11, 82);
    pupil.wins();
}

#[test]
fn the_easy_cocktail_is_not_enough_for_two_huts() {
    let mut pupil = Pupil::hard(WeaponKind::LavaCocktail);
    pupil.throw(50, 65);
    pupil.is_not_won();
}

#[test]
fn acid_eats_the_thick_bridge() {
    let mut pupil = Pupil::medium(WeaponKind::AcidFlask);
    pupil.throw(11, 91);
    pupil.wins();
}

#[test]
fn acid_melts_through_the_ceiling() {
    let mut pupil = Pupil::hard(WeaponKind::AcidFlask);
    pupil.throw(8, 82);
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::RockWall);
    pupil.walk_to(317);
    pupil.shoot(15);
    pupil.next_turn();
    pupil.shoot(50);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
}

#[test]
fn a_wall_makes_a_stair_up_the_cliff() {
    let mut pupil = Pupil::hard(WeaponKind::RockWall);
    pupil.walk_to(308);
    pupil.shoot(50);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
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
    let mut pupil = Pupil::medium(WeaponKind::Girder);
    pupil.point(324, 117);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
}

#[test]
fn two_girders_chain_over_the_lava() {
    let mut pupil = Pupil::hard(WeaponKind::Girder);
    pupil.point(336, 132);
    pupil.next_turn();
    pupil.point(348, 129);
    pupil.next_turn();
    pupil.hop_right();
    pupil.wins();
}

#[test]
fn the_easy_girder_falls_short() {
    let mut pupil = Pupil::hard(WeaponKind::Girder);
    pupil.point(335, 132);
    pupil.next_turn();
    assert_eq!(pupil.course.step(), 0);
}

fn lay_stairs(pupil: &mut Pupil, x: i32, y: i32) {
    pupil.order(Command::SetTarget(IVec2 { x, y }));
    pupil.fire();
}

fn climb_to(pupil: &mut Pupil, x: i32) {
    pupil.walk_to(x);
    pupil.wait(20);
}

#[test]
fn stairs_reach_the_ledge() {
    let mut pupil = Pupil::at(WeaponKind::Stairs, Level::Easy);
    lay_stairs(&mut pupil, 304, 129);
    pupil.next_turn();
    climb_to(&mut pupil, 350);
    pupil.wins();
}

#[test]
fn stairs_cross_over_the_lava() {
    let mut pupil = Pupil::at(WeaponKind::Stairs, Level::Medium);
    lay_stairs(&mut pupil, 304, 129);
    pupil.next_turn();
    climb_to(&mut pupil, 350);
    pupil.wins();
}

#[test]
fn two_stairs_chain_to_the_high_ledge() {
    let mut pupil = Pupil::at(WeaponKind::Stairs, Level::Hard);
    lay_stairs(&mut pupil, 292, 129);
    pupil.next_turn();
    lay_stairs(&mut pupil, 328, 105);
    pupil.next_turn();
    climb_to(&mut pupil, 374);
    pupil.wins();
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
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Easy);
    pupil.fire();
    pupil.next_turn();
    climb_to(&mut pupil, 312);
    pupil.wins();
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
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Medium);
    pupil.walk_to(310);
    pupil.wait(20);
    pupil.fire();
    pupil.next_turn();
    climb_to(&mut pupil, 342);
    pupil.wins();
}

#[test]
fn the_hidden_target_falls_from_the_crenels() {
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Hard);
    pupil.fire();
    pupil.next_turn();
    pupil.walk_to(290);
    pupil.wait(20);
    pupil.order(Command::SelectWeapon(WeaponKind::Rifle));
    pupil.shoot(-18);
    pupil.wins();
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
    let mut pupil = Pupil::at(WeaponKind::Interceptor, Level::Easy);
    raise_defence(&mut pupil, 300);
    sit_out(&mut pupil);
    pupil.wins();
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
    let mut pupil = Pupil::at(WeaponKind::Interceptor, Level::Medium);
    raise_defence(&mut pupil, 300);
    sit_out(&mut pupil);
    pupil.wins();
}

#[test]
fn one_defence_is_enough_to_survive_both_attacks() {
    let mut pupil = Pupil::at(WeaponKind::Interceptor, Level::Hard);
    raise_defence(&mut pupil, 260);
    sit_out(&mut pupil);
    pupil.wins();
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
        pupil.order(Command::SkipTurn);
        pupil.until(Buttons::empty(), |course| {
            course.outcome().is_some() || course.game().phase() != Phase::Action
        });
    }
}

#[test]
fn the_walker_is_caught_by_the_tesla() {
    let mut pupil = Pupil::at(WeaponKind::Tesla, Level::Easy);
    raise_tesla(&mut pupil, 330);
    skip_until_judged(&mut pupil);
    pupil.wins();
}

#[test]
fn the_water_carries_the_current_to_the_far_target() {
    let mut pupil = Pupil::at(WeaponKind::Tesla, Level::Medium);
    raise_tesla(&mut pupil, 292);
    skip_until_judged(&mut pupil);
    pupil.wins();
}

#[test]
fn the_target_is_shocked_while_the_pupil_stays_dry() {
    let mut pupil = Pupil::at(WeaponKind::Tesla, Level::Hard);
    walk_left_jumping_to(&mut pupil, 240);
    raise_tesla(&mut pupil, 256);
    skip_until_judged(&mut pupil);
    pupil.wins();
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
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Easy);
    raise_fan(&mut pupil, 256);
    pupil.next_turn();
    pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
    pupil.throw(16, 85);
    skip_until_judged(&mut pupil);
    pupil.wins();
}

#[test]
fn without_the_wind_the_rocket_falls_short() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Easy);
    pupil.walk_to(278);
    pupil.wait(20);
    pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
    pupil.throw(16, 90);
    pupil.next_turn();
    pupil.is_not_won();
}

#[test]
fn the_wind_carries_the_pupil_over_the_pit() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Medium);
    raise_fan(&mut pupil, 266);
    pupil.next_turn();
    pupil.walk_to(288);
    pupil.wait(20);
    pupil.hold(Buttons::JUMP, 1);
    pupil.wait(20);
    pupil.hold(Buttons::JUMP, 1);
    pupil.wait(200);
    pupil.wins();
}

#[test]
fn the_wind_turns_the_rocket_back() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Hard);
    if pupil.course.pupil().facing == Facing::Right {
        pupil.hold(Buttons::LEFT, 1);
        pupil.wait(2);
    }
    raise_fan(&mut pupil, 368);
    sit_out(&mut pupil);
    pupil.wins();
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
