use sf_core::IVec2;
use sf_game::tutorial::{Course, Defeat, Level, Outcome, PUPIL, Subject};
use sf_game::{Buttons, Command, Phase, TickInput, WeaponCategory, WeaponKind};

const PATIENCE: u32 = 3000;

struct Pupil {
    course: Course,
}

impl Pupil {
    fn at(weapon: WeaponKind, level: Level) -> Pupil {
        Pupil {
            course: Course::new(Subject::Weapon(weapon), level),
        }
    }

    fn medium(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Medium)
    }

    fn hard(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Hard)
    }

    fn x(&self) -> i32 {
        self.course.pupil().rect().min_x
    }

    fn step(&mut self, buttons: Buttons, commands: Vec<Command>) {
        self.course.tick(TickInput { buttons, commands });
    }

    fn hold(&mut self, buttons: Buttons, ticks: u32) {
        for _ in 0..ticks {
            self.step(buttons, Vec::new());
        }
    }

    fn wait(&mut self, ticks: u32) {
        self.hold(Buttons::empty(), ticks);
    }

    fn order(&mut self, command: Command) {
        self.step(Buttons::empty(), vec![command]);
    }

    fn until(&mut self, buttons: Buttons, done: impl Fn(&Course) -> bool) {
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

    fn walk_to(&mut self, x: i32) {
        let right = self.x() < x;
        let buttons = if right { Buttons::RIGHT } else { Buttons::LEFT };
        self.until(buttons, |course| {
            let now = course.pupil().rect().min_x;
            if right { now >= x } else { now <= x }
        });
    }

    fn aim(&mut self, degrees: i32) {
        let buttons = if self.course.pupil().aim_degrees < degrees {
            Buttons::UP
        } else {
            Buttons::DOWN
        };
        self.until(buttons, |course| course.pupil().aim_degrees == degrees);
    }

    fn fire(&mut self) {
        self.hold(Buttons::FIRE, 1);
        self.wait(1);
    }

    fn shoot(&mut self, degrees: i32) {
        self.aim(degrees);
        self.fire();
    }

    fn throw(&mut self, degrees: i32, power: u32) {
        self.aim(degrees);
        self.hold(Buttons::FIRE, power);
        self.wait(1);
    }

    fn mark_first_target(&mut self) {
        let target: IVec2 = self.course.game().units()[1].center();
        self.order(Command::SetTarget(target));
    }

    fn next_turn(&mut self) {
        self.until(Buttons::empty(), |course| {
            course.game().phase() != Phase::Action
        });
        self.until(Buttons::empty(), |course| {
            course.game().phase() == Phase::Action && course.game().active_player() == Some(PUPIL)
        });
    }

    fn wins(&mut self) {
        self.until(Buttons::empty(), |course| course.outcome().is_some());
        assert_eq!(self.course.outcome(), Some(Outcome::Won));
    }

    fn is_not_won(&mut self) {
        self.wait(900);
        assert_ne!(self.course.outcome(), Some(Outcome::Won));
    }
}

fn fits_the_frame(weapons: &[WeaponKind]) {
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
