use sf_core::IVec2;
use sf_game::tutorial::{Course, Defeat, Level, Outcome, PUPIL, Subject};
use sf_game::{Buttons, Command, Phase, TickInput, WeaponCategory, WeaponKind};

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

    pub(crate) fn wins(&mut self) {
        self.until(Buttons::empty(), |course| course.outcome().is_some());
        assert_eq!(self.course.outcome(), Some(Outcome::Won));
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
fn the_machine_gun_sweeps_two_targets() {
    let mut pupil = Pupil::medium(WeaponKind::MachineGun);
    pupil.shoot(-4);
    pupil.next_turn();
    pupil.shoot(21);
    pupil.wins();
}

#[test]
fn the_machine_gun_waits_for_the_walker() {
    let mut pupil = Pupil::hard(WeaponKind::MachineGun);
    pupil.order(Command::SkipTurn);
    pupil.next_turn();
    pupil.shoot(0);
    pupil.wins();
}

#[test]
fn the_easy_burst_is_too_weak_from_afar() {
    let mut pupil = Pupil::hard(WeaponKind::MachineGun);
    pupil.fire();
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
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
